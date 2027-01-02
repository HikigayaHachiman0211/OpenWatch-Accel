#!/usr/bin/env node
// Localhost-only SOCKS5 TCP pre-warm bridge for OpenWatch launcher lobby probes (TCP 13724/13726).
//
// Why this exists:
//   OpenWatchLauncher measures "lobby ping" inside lobbyRoundTrip() by starting time.Now()
//   AFTER net.Dialer.DialContext() returns, then sending a JAM status request on TCP 13724.
//   Under TUN proxies (Mihomo/Netch/sing-box), the local TUN stack answers TCP SYN-ACK in ~0.2ms
//   BEFORE the upstream SOCKS5+LeiGod handshake completes. That pushes the full LeiGod TCP dial
//   handshake (~60-75ms) inside time.Now()..time.Since(), inflating a 45ms link to ~115-125ms.
//
// How this fixes it cleanly with zero idle server spam:
//   - Only TCP 13724/13726 are routed here; all in-game UDP (13730), voice, and game channels
//     continue directly to leigod-oss-core without any extra hop.
//   - Trigger 1: When the launcher probes <ip>:13726 (DiscoverServerInfo/DiscoverLobby), we
//     immediately pre-dial 1 upstream TCP socket to <ip>:13724 via leigod-oss-core so it is
//     already connected ~100ms later when lobbyRoundTrip() hits <ip>:13724.
//   - Trigger 2: While the launcher stays open polling <ip>:13724 on its ~5s cadence, we schedule
//     a single pre-dial ~0.9s before the next expected poll. If unused within 2.4s (launcher closed
//     or switched server), the socket closes and scheduling stops completely (0 idle traffic).
//   - Byte-for-byte transparent: zero bytes are altered or spoofed; the launcher measures the real
//     1-RTT JAM request/response across the real LeiGod tunnel.
import net from 'node:net';
import dns from 'node:dns/promises';
import process from 'node:process';

function arg(name, fallback = undefined) {
  const i = process.argv.indexOf(name);
  return i >= 0 && i + 1 < process.argv.length ? process.argv[i + 1] : fallback;
}

const isSelftest = process.argv.includes('--selftest');
const listenHost = arg('--listen-host', '127.0.0.1');
const listenPort = Number(arg('--listen-port', '17896'));
const upstreamHost = arg('--upstream-host', '127.0.0.1');
const upstreamPort = Number(arg('--upstream-port', '17894'));
const lobbyPort = Number(arg('--lobby-port', '13724'));
const infoPort = Number(arg('--info-port', '13726'));
const warmTtlMs = Number(arg('--warm-ttl-ms', '2400'));
const leadMs = Number(arg('--lead-ms', '900'));
const verbose = process.argv.includes('--verbose');

function log(...args) {
  if (verbose) console.log(new Date().toISOString(), '[lobby-warm]', ...args);
}

const dnsCache = new Map();
async function resolveIpv4(name) {
  if (/^\d{1,3}(\.\d{1,3}){3}$/.test(name)) return name;
  const now = Date.now();
  const hit = dnsCache.get(name);
  if (hit && hit.expiresAt > now) return hit.address;
  const { address } = await dns.lookup(name, { family: 4 });
  if (dnsCache.size > 64) dnsCache.clear();
  dnsCache.set(name, { address, expiresAt: now + 60_000 });
  return address;
}

function socks5Reply(socket, code) {
  if (!socket.destroyed) {
    socket.write(Buffer.from([5, code, 0, 1, 0, 0, 0, 0, 0, 0]));
  }
}

function dialUpstreamSocks5(upHost, upPort, targetIp, targetPort, timeoutMs = 8000) {
  return new Promise((resolve, reject) => {
    const ipParts = targetIp.split('.').map(Number);
    if (ipParts.length !== 4 || ipParts.some(x => !Number.isInteger(x) || x < 0 || x > 255)) {
      reject(new Error(`invalid IPv4 target: ${targetIp}`));
      return;
    }
    const sock = net.connect({ host: upHost, port: upPort });
    sock.setNoDelay(true);
    sock.setKeepAlive(true, 15_000);
    let settled = false;
    let stage = 'greeting';
    let buf = Buffer.alloc(0);

    const fail = err => {
      if (settled) return;
      settled = true;
      sock.setTimeout(0);
      sock.destroy();
      reject(err);
    };

    sock.setTimeout(timeoutMs, () => fail(new Error('upstream socks5 handshake timeout')));
    sock.on('error', fail);
    sock.on('close', () => {
      if (!settled) fail(new Error('upstream closed during handshake'));
    });

    sock.once('connect', () => {
      // No-auth SOCKS5 greeting
      sock.write(Buffer.from([0x05, 0x01, 0x00]));
    });

    const onData = chunk => {
      buf = Buffer.concat([buf, chunk]);
      if (stage === 'greeting') {
        if (buf.length < 2) return;
        if (buf[0] !== 0x05 || buf[1] !== 0x00) {
          fail(new Error(`upstream socks5 auth rejected: ${buf[0]},${buf[1]}`));
          return;
        }
        buf = buf.subarray(2);
        stage = 'connect';
        const req = Buffer.alloc(10);
        req[0] = 0x05;
        req[1] = 0x01; // CONNECT
        req[2] = 0x00;
        req[3] = 0x01; // IPv4
        req[4] = ipParts[0];
        req[5] = ipParts[1];
        req[6] = ipParts[2];
        req[7] = ipParts[3];
        req.writeUInt16BE(targetPort, 8);
        sock.write(req);
      }
      if (stage === 'connect') {
        if (buf.length < 4) return;
        if (buf[0] !== 0x05 || buf[1] !== 0x00) {
          fail(new Error(`upstream socks5 connect failed: rep=${buf[1]}`));
          return;
        }
        const atyp = buf[3];
        let need = 10;
        if (atyp === 1) need = 10;
        else if (atyp === 4) need = 22;
        else if (atyp === 3) {
          if (buf.length < 5) return;
          need = 7 + buf[4];
        } else {
          fail(new Error(`unknown socks5 reply atyp=${atyp}`));
          return;
        }
        if (buf.length < need) return;
        const extra = buf.subarray(need);
        settled = true;
        sock.removeListener('data', onData);
        sock.removeListener('error', fail);
        sock.setTimeout(0);
        if (extra.length > 0) sock.unshift(extra);
        resolve(sock);
      }
    };

    sock.on('data', onData);
  });
}

function createWarmBridge({
  lHost,
  lPort,
  uHost,
  uPort,
  lbyPort,
  infPort,
  ttlMs,
  preLeadMs,
}) {
  // Per-IP warm state (capped at 2 IPs, 1 warm socket each)
  // state: { sock, expiresTimer, inFlight, nextTimer, lastHitAt, intervalMs }
  const states = new Map();
  const MAX_IPS = 2;

  function dropWarmSocket(st, reason) {
    if (st.expiresTimer) {
      clearTimeout(st.expiresTimer);
      st.expiresTimer = null;
    }
    if (st.sock) {
      const s = st.sock;
      st.sock = null;
      s.removeAllListeners();
      s.on('error', () => {});
      s.destroy();
      log(`dropped warm socket (${reason})`);
    }
  }

  function evictIfNeeded(keepIp) {
    if (states.size < MAX_IPS || states.has(keepIp)) return;
    let oldestIp = null;
    let oldestAt = Infinity;
    for (const [ip, st] of states.entries()) {
      if (st.lastHitAt < oldestAt) {
        oldestAt = st.lastHitAt;
        oldestIp = ip;
      }
    }
    if (oldestIp) {
      const st = states.get(oldestIp);
      if (st.nextTimer) clearTimeout(st.nextTimer);
      dropWarmSocket(st, `evict ${oldestIp}`);
      states.delete(oldestIp);
    }
  }

  function getOrCreateState(ip) {
    let st = states.get(ip);
    if (!st) {
      evictIfNeeded(ip);
      st = {
        sock: null,
        expiresTimer: null,
        inFlight: null,
        nextTimer: null,
        lastHitAt: Date.now(),
        intervalMs: 5000,
      };
      states.set(ip, st);
    }
    return st;
  }

  function isUsable(sock) {
    return sock && !sock.destroyed && sock.writable && !sock.readableEnded;
  }

  function startPreWarm(ip, trigger) {
    const st = getOrCreateState(ip);
    if (isUsable(st.sock) || st.inFlight) return;
    log(`pre-warm ${ip}:${lbyPort} (${trigger})`);
    const p = dialUpstreamSocks5(uHost, uPort, ip, lbyPort, 6000)
      .then(sock => {
        if (st.inFlight === p) st.inFlight = null;
        if (!isUsable(sock)) {
          sock.destroy();
          return null;
        }
        // If another warm socket somehow appeared, discard older
        if (st.sock) dropWarmSocket(st, 'replace');
        st.sock = sock;
        const onDead = () => {
          if (st.sock === sock) {
            st.sock = null;
            if (st.expiresTimer) {
              clearTimeout(st.expiresTimer);
              st.expiresTimer = null;
            }
          }
        };
        sock.once('close', onDead);
        sock.once('end', onDead);
        sock.once('error', onDead);
        st.expiresTimer = setTimeout(() => {
          // Unused warm socket expired -> launcher closed or switched server -> stop scheduling!
          if (st.nextTimer) {
            clearTimeout(st.nextTimer);
            st.nextTimer = null;
          }
          dropWarmSocket(st, `idle TTL ${ttlMs}ms for ${ip}`);
        }, ttlMs);
        st.expiresTimer.unref?.();
        return sock;
      })
      .catch(err => {
        if (st.inFlight === p) st.inFlight = null;
        log(`pre-warm ${ip}:${lbyPort} failed: ${err.message}`);
        return null;
      });
    st.inFlight = p;
  }

  async function acquireLobbySocket(ip) {
    const st = getOrCreateState(ip);
    const now = Date.now();
    const delta = now - st.lastHitAt;
    if (delta >= 2200 && delta <= 15_000) {
      // Exponential moving average of launcher's real poll cadence (usually ~5000ms)
      st.intervalMs = Math.round(st.intervalMs * 0.5 + delta * 0.5);
    }
    st.lastHitAt = now;

    // Schedule next single pre-warm ~preLeadMs before next expected poll
    if (st.nextTimer) {
      clearTimeout(st.nextTimer);
      st.nextTimer = null;
    }
    const waitNext = Math.max(600, st.intervalMs - preLeadMs);
    st.nextTimer = setTimeout(() => {
      st.nextTimer = null;
      startPreWarm(ip, `cadence ${st.intervalMs}ms`);
    }, waitNext);
    st.nextTimer.unref?.();

    // 1. Instant hit on already-warm socket
    if (isUsable(st.sock)) {
      const s = st.sock;
      st.sock = null;
      if (st.expiresTimer) {
        clearTimeout(st.expiresTimer);
        st.expiresTimer = null;
      }
      s.removeAllListeners('close');
      s.removeAllListeners('end');
      s.removeAllListeners('error');
      log(`HIT warm socket ${ip}:${lbyPort}`);
      return s;
    }

    // 2. Join an in-flight pre-warm dial if one is already nearly done
    if (st.inFlight) {
      const inflight = st.inFlight;
      await inflight;
      if (isUsable(st.sock)) {
        const s = st.sock;
        st.sock = null;
        if (st.expiresTimer) {
          clearTimeout(st.expiresTimer);
          st.expiresTimer = null;
        }
        s.removeAllListeners('close');
        s.removeAllListeners('end');
        s.removeAllListeners('error');
        log(`HIT in-flight warm socket ${ip}:${lbyPort}`);
        return s;
      }
    }

    // 3. Cold fallback: direct upstream dial
    log(`COLD dial ${ip}:${lbyPort}`);
    return dialUpstreamSocks5(uHost, uPort, ip, lbyPort, 8000);
  }

  const server = net.createServer(client => {
    client.setNoDelay(true);
    client.setKeepAlive(true, 15_000);
    let stage = 'greeting';
    let pending = Buffer.alloc(0);
    let remote = null;
    let finished = false;
    let processing = false;

    const closeBoth = () => {
      client.destroy();
      if (remote) remote.destroy();
    };
    client.setTimeout(20_000, closeBoth);

    const onGreeting = data => {
      if (data.length < 2 + data[1]) return false;
      if (data[0] !== 5) throw new Error('not socks5');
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
      if (data[0] !== 5) throw new Error('bad version');
      const cmd = data[1];
      const atyp = data[3];
      let off = 4;
      let host;
      if (atyp === 1) {
        if (data.length < off + 6) return false;
        host = Array.from(data.subarray(off, off + 4)).join('.');
        off += 4;
      } else if (atyp === 3) {
        if (data.length < off + 1) return false;
        const n = data[off++];
        if (data.length < off + n + 2) return false;
        host = await resolveIpv4(data.subarray(off, off + n).toString('utf8'));
        off += n;
      } else {
        socks5Reply(client, 8);
        return true;
      }
      const port = data.readUInt16BE(off);
      pending = data.subarray(off + 2);
      if (cmd !== 1) {
        socks5Reply(client, 7);
        return true;
      }

      stage = 'connecting';
      try {
        if (port === infPort) {
          // Launcher always probes 13726 right before 13724 (~100ms later)
          startPreWarm(host, `triggered by ${infPort}`);
          remote = await dialUpstreamSocks5(uHost, uPort, host, port, 8000);
        } else if (port === lbyPort) {
          remote = await acquireLobbySocket(host);
        } else {
          remote = await dialUpstreamSocks5(uHost, uPort, host, port, 8000);
        }
      } catch (err) {
        log(`connect ${host}:${port} failed: ${err.message}`);
        socks5Reply(client, 5);
        client.destroy();
        return true;
      }

      if (client.destroyed) {
        remote.destroy();
        return true;
      }
      client.setTimeout(0);
      remote.setTimeout(0);
      remote.on('error', closeBoth);
      remote.on('close', () => client.destroy());
      socks5Reply(client, 0);
      if (pending.length) {
        const rest = pending;
        pending = Buffer.alloc(0);
        remote.write(rest);
      }
      client.pipe(remote);
      remote.pipe(client);
      stage = 'stream';
      finished = true;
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
          if (stage === 'greeting' && onGreeting(pending)) progressed = true;
          else if (stage === 'request') progressed = await onRequest(pending);
          if (stage === 'connecting' || stage === 'stream' || client.destroyed) break;
          if (stage === 'request' && pending.length > 262) {
            socks5Reply(client, 1);
            client.destroy();
            break;
          }
        }
      } catch (err) {
        log('client error:', err.message);
        socks5Reply(client, 1);
        client.destroy();
      } finally {
        processing = false;
      }
    });
    client.on('error', () => {});
    client.on('close', () => {
      if (remote) remote.destroy();
    });
  });

  function cleanupAll() {
    for (const st of states.values()) {
      if (st.nextTimer) clearTimeout(st.nextTimer);
      dropWarmSocket(st, 'shutdown');
    }
    states.clear();
  }

  return { server, states, cleanupAll };
}

async function runSelftest() {
  // 1. Mock target echo server on random port with 20ms application RTT
  const echoSrv = net.createServer(s => {
    s.on('data', d => {
      setTimeout(() => {
        if (!s.destroyed) s.write(d);
      }, 20);
    });
  });
  await new Promise(r => echoSrv.listen(0, '127.0.0.1', r));
  const targetPort = echoSrv.address().port;

  // 1b. Mock info server on random free port (simulates 13726 DiscoverLobby)
  const infoSrv = net.createServer(s => s.end('OK'));
  await new Promise(r => infoSrv.listen(0, '127.0.0.1', r));
  const mockInfoPort = infoSrv.address().port;

  // 2. Mock upstream SOCKS5 proxy simulating 70ms LeiGod handshake overhead
  const mockUp = net.createServer(c => {
    let st = 0;
    let buf = Buffer.alloc(0);
    c.on('data', chunk => {
      buf = Buffer.concat([buf, chunk]);
      if (st === 0 && buf.length >= 3) {
        buf = buf.subarray(2 + buf[1]);
        c.write(Buffer.from([5, 0]));
        st = 1;
      }
      if (st === 1 && buf.length >= 10) {
        const dstPort = buf.readUInt16BE(8);
        const rest = buf.subarray(10);
        st = 2;
        setTimeout(() => {
          const up = net.connect({ host: '127.0.0.1', port: dstPort }, () => {
            c.write(Buffer.from([5, 0, 0, 1, 0, 0, 0, 0, 0, 0]));
            if (rest.length) up.write(rest);
            c.pipe(up);
            up.pipe(c);
          });
          up.on('error', () => c.destroy());
        }, 70);
      }
    });
  });
  await new Promise(r => mockUp.listen(0, '127.0.0.1', r));
  const mockUpPort = mockUp.address().port;

  // 3. Start our warm bridge in front of mockUp
  const bridge = createWarmBridge({
    lHost: '127.0.0.1',
    lPort: 0,
    uHost: '127.0.0.1',
    uPort: mockUpPort,
    lbyPort: targetPort,
    infPort: mockInfoPort,
    ttlMs: 600,
    preLeadMs: 250,
  });
  await new Promise(r => bridge.server.listen(0, '127.0.0.1', r));
  const bridgePort = bridge.server.address().port;

  async function measureSimLauncherProbe(port) {
    // Simulates Mihomo fake-SYN-ACK: timer starts BEFORE upstream socks5 handshake completes
    const t0 = performance.now();
    const s = await dialUpstreamSocks5('127.0.0.1', bridgePort, '127.0.0.1', port, 4000);
    const payload = Buffer.from('JAM-PROBE-PING');
    const resp = await new Promise((resolve, reject) => {
      s.once('data', resolve);
      s.once('error', reject);
      s.write(payload);
    });
    const elapsed = performance.now() - t0;
    s.destroy();
    if (!resp.equals(payload)) throw new Error('payload mismatch');
    return elapsed;
  }

  try {
    // Cold hit: includes 70ms upstream handshake + 20ms target echo ~= 90ms
    const coldMs = await measureSimLauncherProbe(targetPort);

    // Trigger pre-warm via infoPort (13726 -> pre-warms 13724 in parallel!)
    const sInfo = await dialUpstreamSocks5('127.0.0.1', bridgePort, '127.0.0.1', mockInfoPort, 4000);
    sInfo.destroy();
    await new Promise(r => setTimeout(r, 120));

    // Warm hit: skips 70ms handshake, measures only real 20ms echo!
    const warmMs = await measureSimLauncherProbe(targetPort);

    if (!(coldMs >= 75 && warmMs <= 50 && coldMs - warmMs >= 45)) {
      throw new Error(`unexpected timing cold=${coldMs.toFixed(1)}ms warm=${warmMs.toFixed(1)}ms`);
    }

    // Verify idle TTL cleanup stops warm socket cleanly
    await new Promise(r => setTimeout(r, 750));
    const st = bridge.states.get('127.0.0.1');
    if (st && st.sock !== null) {
      throw new Error('warm socket failed to expire after idle TTL');
    }
    console.log(
      `selftest ok: cold=${coldMs.toFixed(1)}ms -> warm=${warmMs.toFixed(1)}ms (saved ${(coldMs - warmMs).toFixed(1)}ms, idle TTL verified)`
    );
  } finally {
    bridge.cleanupAll();
    bridge.server.close();
    infoSrv.close();
    mockUp.close();
    echoSrv.close();
  }
}

if (isSelftest) {
  runSelftest().catch(err => {
    console.error('selftest failed:', err.message);
    process.exit(1);
  });
} else {
  if (
    !Number.isInteger(listenPort) || listenPort < 1 || listenPort > 65535 ||
    !Number.isInteger(upstreamPort) || upstreamPort < 1 || upstreamPort > 65535
  ) {
    console.error('invalid listen/upstream port');
    process.exit(2);
  }
  const bridge = createWarmBridge({
    lHost: listenHost,
    lPort: listenPort,
    uHost: upstreamHost,
    uPort: upstreamPort,
    lbyPort: lobbyPort,
    infPort: infoPort,
    ttlMs: warmTtlMs,
    preLeadMs: leadMs,
  });
  bridge.server.on('error', err => {
    console.error('lobby-warm listen error:', err.message);
    process.exit(1);
  });
  bridge.server.listen(listenPort, listenHost, () => {
    console.log(
      `leigod-lobby-warm listening ${listenHost}:${listenPort} -> ${upstreamHost}:${upstreamPort} (ports ${lobbyPort}/${infoPort})`
    );
  });
  const shutdown = () => {
    bridge.cleanupAll();
    bridge.server.close(() => process.exit(0));
    setTimeout(() => process.exit(0), 1000).unref();
  };
  process.on('SIGINT', shutdown);
  process.on('SIGTERM', shutdown);
}
