#!/usr/bin/env node
// Verify that the UU process-mode bridge really reaches a remote TCP endpoint.
// Target 1.1.1.1:853 + SNI cloudflare-dns.com performs a verifiable TLS handshake.
import net from 'node:net';
import tls from 'node:tls';

function arg(name, fallback) {
  const i = process.argv.indexOf(name);
  return i >= 0 && i + 1 < process.argv.length ? process.argv[i + 1] : fallback;
}

const proxyHost = arg('--proxy-host', '127.0.0.1');
const proxyPort = Number(arg('--proxy-port', '17895'));
const targetHost = arg('--target-host', '1.1.1.1');
const targetPort = Number(arg('--target-port', '853'));
const sni = arg('--tls-sni', 'cloudflare-dns.com');
const timeoutMs = Number(arg('--timeout-ms', '8000'));
const noTls = process.argv.includes('--no-tls');
const started = Date.now();
let done = false;
let socket;
let stage = 'greeting';

function finish(value) {
  if (done) return;
  done = true;
  clearTimeout(timer);
  try { socket?.destroy(); } catch {}
  console.log(JSON.stringify({ ...value, ok: !!value.ok, elapsed_ms: Date.now() - started, target: `${targetHost}:${targetPort}`, tls: !noTls }));
  process.exit(value.ok ? 0 : 1);
}

const timer = setTimeout(() => finish({ ok: false, error: 'timeout' }), timeoutMs);
try {
  socket = net.connect({ host: proxyHost, port: proxyPort });
  socket.setNoDelay(true);
  socket.once('connect', () => {
    socket.write(Buffer.from([5, 1, 0]));
  });
  socket.on('data', response => {
    if (stage === 'greeting') {
      if (response.length !== 2 || response[0] !== 5 || response[1] !== 0) {
        finish({ ok: false, error: 'SOCKS greeting rejected' });
        return;
      }
      stage = 'connect';
      const ip = targetHost.split('.').map(Number);
      if (ip.length !== 4) { finish({ ok: false, error: 'probe target must be IPv4' }); return; }
      const req = Buffer.alloc(10);
      req[0] = 5; req[1] = 1; req[2] = 0; req[3] = 1;
      Buffer.from(ip).copy(req, 4);
      req.writeUInt16BE(targetPort, 8);
      socket.write(req);
      return;
    }
    if (stage === 'connect') {
      if (response.length < 10 || response[1] !== 0) {
        finish({ ok: false, error: `SOCKS connect failed: ${response.toString('hex')}` });
        return;
      }
      stage = 'tls';
      if (noTls) { finish({ ok: true, tcp: true }); return; }
      const secure = tls.connect({ socket, rejectUnauthorized: true, servername: sni });
      secure.once('secureConnect', () => {
        const cert = secure.getPeerCertificate();
        finish({ ok: true, protocol: secure.getProtocol(), cipher: secure.getCipher()?.name, peer: cert.subject?.CN });
      });
      secure.once('error', error => finish({ ok: false, error: error.code || error.message }));
    }
  });
  socket.once('error', error => finish({ ok: false, error: error.code || error.message }));
  socket.once('close', () => { if (!done) finish({ ok: false, error: 'closed before verification' }); });
} catch (error) {
  finish({ ok: false, error: error.code || error.message });
}
