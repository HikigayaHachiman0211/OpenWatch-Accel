#!/usr/bin/env node
// Localhost-only SOCKS5 CONNECT bridge to UU's process-mode local proxy.
// UU wire format (22 bytes): 8 zero bytes, uint64-LE Win32 PID, IPv4, uint16-BE port.
// The PID must belong to an executable currently authorized by UU's game ACL.
import net from 'node:net';
import dns from 'node:dns/promises';
import fs from 'node:fs';
import { execFile } from 'node:child_process';
import process from 'node:process';

function arg(name, fallback = undefined) {
  const i = process.argv.indexOf(name);
  return i >= 0 && i + 1 < process.argv.length ? process.argv[i + 1] : fallback;
}

const listenHost = arg('--listen-host', '127.0.0.1');
const listenPort = Number(arg('--listen-port', '17895'));
const proxyHost = arg('--proxy-host', '127.0.0.1');
const proxyPort = Number(arg('--proxy-port', '1111'));
const pidFile = arg('--pid-file');
const fixedPid = arg('--game-pid');
const autoProcess = arg('--auto-detect-process');
const directFallback = process.argv.includes('--direct-fallback');
const verbose = process.argv.includes('--verbose');

if (!Number.isInteger(listenPort) || listenPort < 1 || listenPort > 65535 ||
    !Number.isInteger(proxyPort) || proxyPort < 1 || proxyPort > 65535) {
  console.error('invalid listen/proxy port');
  process.exit(2);
}

let cachedPid = null;
let cachedPidAt = 0;
let pidQueryInFlight = null;

function queryProcessPid(imageName) {
  return new Promise(resolve => {
    execFile(
      'tasklist.exe',
      ['/FI', `IMAGENAME eq ${imageName}`, '/FO', 'CSV', '/NH'],
      { windowsHide: true, timeout: 2500 },
      (err, stdout) => {
        if (err || !stdout) { resolve(null); return; }
        for (const line of String(stdout).split(/\r?\n/)) {
          const m = line.match(/^"([^"]+)","(\d+)"/);
          if (m && m[1].toLowerCase() === imageName.toLowerCase()) {
            const pid = Number(m[2]);
            if (Number.isSafeInteger(pid) && pid > 0) { resolve(pid); return; }
          }
        }
        resolve(null);
      }
    );
  });
}

async function resolveGamePid() {
  if (fixedPid != null) {
    if (!/^\d+$/.test(fixedPid)) return null;
    const pid = Number(fixedPid);
    return Number.isSafeInteger(pid) && pid > 0 ? pid : null;
  }
  const now = Date.now();
  if (now - cachedPidAt < 1500) return cachedPid;
  if (autoProcess) {
    if (!pidQueryInFlight) {
      pidQueryInFlight = queryProcessPid(autoProcess).finally(() => { pidQueryInFlight = null; });
    }
    const found = await pidQueryInFlight;
    if (found !== cachedPid) {
      log(found ? `detected ${autoProcess} PID=${found} (UU tunnel active)` : `${autoProcess} not running (${directFallback ? 'direct passthrough' : 'waiting'})`);
    }
    cachedPid = found;
    cachedPidAt = Date.now();
    return cachedPid;
  }
  if (pidFile) {
    try {
      const raw = fs.readFileSync(pidFile, 'utf8').trim();
      if (/^\d+$/.test(raw)) {
        const pid = Number(raw);
        if (Number.isSafeInteger(pid) && pid > 0) {
          cachedPid = pid;
          cachedPidAt = now;
          return pid;
        }
      }
    } catch { }
  }
  cachedPid = null;
  cachedPidAt = now;
  return null;
}

const dnsCache = new Map();
const DNS_CACHE_TTL_MS = 60_000;
async function resolveIpv4(name) {
  const now = Date.now();
  const hit = dnsCache.get(name);
  if (hit && hit.expiresAt > now) return hit.address;
  const { address } = await dns.lookup(name, { family: 4 });
  if (dnsCache.size > 128) dnsCache.clear();
  dnsCache.set(name, { address, expiresAt: now + DNS_CACHE_TTL_MS });
  return address;
}

function reply(socket, code, atyp = 1) {
  if (socket.destroyed) return;
  if (atyp === 1) socket.write(Buffer.from([5, code, 0, 1, 0, 0, 0, 0, 0, 0]));
  else if (atyp === 4) socket.write(Buffer.from([5, code, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
  else socket.write(Buffer.from([5, code, 0, 3, 0, 0, 0]));
}

function makeUuHeader(pid, host, port) {
  const header = Buffer.alloc(22);
  const ip = host.split('.').map(Number);
  if (ip.length !== 4 || ip.some(x => !Number.isInteger(x) || x < 0 || x > 255)) {
    throw new Error('UU local_proxy only accepts IPv4 targets');
  }
  header.writeBigUInt64LE(BigInt(pid), 8);
  Buffer.from(ip).copy(header, 16);
  header.writeUInt16BE(port, 20);
  return header;
}

function log(...args) {
  if (verbose) console.log(new Date().toISOString(), ...args);
}

const server = net.createServer(client => {
  client.setNoDelay(true);
  client.setKeepAlive(true, 15000);
  let stage = 'greeting';
  let pending = Buffer.alloc(0);
  let remote = null;
  let finished = false;
  let processing = false;
  const closeBoth = () => {
    client.destroy();
    if (remote) remote.destroy();
  };
  client.setTimeout(20000, closeBoth);

  const onGreeting = data => {
    if (data.length < 2 + data[1]) return false;
    if (data[0] !== 5) throw new Error('SOCKS version is not 5');
    const methods = data.subarray(2, 2 + data[1]);
    pending = data.subarray(2 + data[1]);
    if (!methods.includes(0)) {
      client.end(Buffer.from([5, 0xff]));
      return true;
    }
    client.write(Buffer.from([5, 0]));
    stage = 'request';
    return true;
  };

  const onRequest = async data => {
    if (data.length < 4) return false;
    if (data[0] !== 5) throw new Error('bad request version');
    const cmd = data[1];
    const atyp = data[3];
    let offset = 4;
    let host;
    if (atyp === 1) {
      if (data.length < offset + 4 + 2) return false;
      host = Array.from(data.subarray(offset, offset + 4)).join('.');
      offset += 4;
    } else if (atyp === 3) {
      if (data.length < offset + 1) return false;
      const n = data[offset++];
      if (data.length < offset + n + 2) return false;
      const name = data.subarray(offset, offset + n).toString('utf8');
      offset += n;
      host = await resolveIpv4(name);
    } else if (atyp === 4) {
      if (data.length < offset + 16 + 2) return false;
      reply(client, 8);
      return true;
    } else {
      throw new Error('unknown address type');
    }
    const port = data.readUInt16BE(offset);
    pending = data.subarray(offset + 2);
    if (cmd !== 1) {
      reply(client, 7);
      return true;
    }

    const pid = await resolveGamePid();
    let header = null;
    let useDirect = false;
    if (pid != null) {
      try {
        header = makeUuHeader(pid, host, port);
      } catch (error) {
        log('header error', error.message);
        reply(client, 1);
        return true;
      }
    } else if (directFallback) {
      useDirect = true;
    } else {
      log('header error', 'no valid game PID (waiting for Overwatch.exe)');
      reply(client, 1);
      return true;
    }

    stage = 'connecting';
    remote = useDirect
      ? net.connect({ host, port })
      : net.connect({ host: proxyHost, port: proxyPort });
    remote.setNoDelay(true);
    remote.setKeepAlive(true, 15000);
    remote.setTimeout(20000, () => remote.destroy());
    remote.once('connect', () => {
      if (client.destroyed) { remote.destroy(); return; }
      client.setTimeout(0);
      remote.setTimeout(0);
      if (header) remote.write(header);
      client.write(Buffer.from([5, 0, 0, 1, 0, 0, 0, 0, 0, 0]));
      if (pending.length) {
        const rest = pending;
        pending = Buffer.alloc(0);
        remote.write(rest);
      }
      client.pipe(remote);
      remote.pipe(client);
      log(useDirect ? 'open(direct-pregame)' : `open(uu pid=${pid})`, `${host}:${port}`);
      stage = 'stream';
      finished = true;
    });
    remote.on('error', error => {
      log('upstream error', `${host}:${port}`, error.code || error.message);
      if (!useDirect) cachedPidAt = 0;
      if (!finished) reply(client, 5);
      closeBoth();
    });
    remote.on('close', () => {
      if (!finished) {
        if (!useDirect) cachedPidAt = 0;
        reply(client, 5);
        client.destroy();
      }
    });
    return true;
  };

  client.on('data', async chunk => {
    if (finished) return;
    pending = Buffer.concat([pending, chunk]);
    if (processing || stage === 'connecting') return;
    processing = true;
    try {
      let progressed = true;
      while (progressed && !finished) {
        progressed = false;
        if (stage === 'greeting' && onGreeting(pending)) { progressed = true; }
        else if (stage === 'request') {
          progressed = await onRequest(pending);
        }
        if (stage === 'connecting' || stage === 'stream' || client.destroyed) break;
        if (stage === 'request' && pending.length > 262) { reply(client, 1); client.destroy(); break; }
      }
    } catch (error) {
      log('request error', error.message);
      reply(client, 1);
      client.destroy();
    } finally {
      processing = false;
    }
  });
  client.on('error', () => {});
  client.on('close', () => { if (remote) remote.destroy(); });
  log('accept');
});

server.on('error', error => {
  console.error('bridge listen error:', error.message);
  process.exit(1);
});
server.listen(listenPort, listenHost, () => {
  console.log(`uu-socks-bridge listening ${listenHost}:${listenPort} -> ${proxyHost}:${proxyPort}`);
});

function shutdown() {
  server.close(() => process.exit(0));
  setTimeout(() => process.exit(0), 1000).unref();
}
process.on('SIGINT', shutdown);
process.on('SIGTERM', shutdown);
