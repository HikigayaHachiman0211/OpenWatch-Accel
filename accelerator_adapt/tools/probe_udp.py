#!/usr/bin/env python3
"""Check a local no-auth SOCKS5 UDP ASSOCIATE relay with a DNS datagram."""
from __future__ import annotations

import argparse
import ipaddress
import json
import socket
import struct
import time

# A minimal DNS A query for example.com (EDNS-free) sent to the relay target.
DNS_QUERY = bytes.fromhex(
    "abcd01000001000000000000076578616d706c6503636f6d0000010001"
)


def recv_exact(sock: socket.socket, n: int) -> bytes:
    out = b""
    while len(out) < n:
        part = sock.recv(n - len(out))
        if not part:
            raise ConnectionError("SOCKS5 peer closed the connection")
        out += part
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--proxy", default="127.0.0.1:17894")
    ap.add_argument("--target", default="1.1.1.1:53")
    ap.add_argument("--timeout", type=float, default=8.0)
    args = ap.parse_args()
    host, port_s = args.proxy.rsplit(":", 1)
    target_host, target_port_s = args.target.rsplit(":", 1)
    target_ip = ipaddress.IPv4Address(target_host).packed
    target_port = int(target_port_s)
    started = time.perf_counter()
    ctl = socket.create_connection((host, int(port_s)), timeout=args.timeout)
    try:
        ctl.settimeout(args.timeout)
        ctl.sendall(b"\x05\x01\x00")
        if recv_exact(ctl, 2) != b"\x05\x00":
            raise ConnectionError("SOCKS5 no-auth method rejected")
        ctl.sendall(b"\x05\x03\x00\x01\x00\x00\x00\x00\x00\x00")
        head = recv_exact(ctl, 4)
        if head[:2] != b"\x05\x00":
            raise ConnectionError(f"SOCKS5 UDP ASSOCIATE rejected: reply={head[1]}")
        if head[3] == 1:
            raw = recv_exact(ctl, 6)
            bound_ip, bound_port = socket.inet_ntoa(raw[:4]), struct.unpack("!H", raw[4:])[0]
        elif head[3] == 4:
            raw = recv_exact(ctl, 18)
            bound_ip, bound_port = socket.inet_ntop(socket.AF_INET6, raw[:16]), struct.unpack("!H", raw[16:])[0]
        else:
            raise ConnectionError("unexpected UDP relay address type")
        if bound_ip == "0.0.0.0":
            bound_ip = ctl.getsockname()[0]
        udp = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        try:
            udp.settimeout(args.timeout)
            packet = b"\x00\x00\x00\x01" + target_ip + struct.pack("!H", target_port) + DNS_QUERY
            udp.sendto(packet, (bound_ip, bound_port))
            reply, _ = udp.recvfrom(4096)
            if reply[:4] != b"\x00\x00\x00\x01":
                raise ConnectionError("unexpected SOCKS5 UDP response header")
            payload = reply[10:]
            dns_ok = payload[:2] == DNS_QUERY[:2] and (payload[3] & 0x0F) == 0
            print(json.dumps({"ok": dns_ok, "relay": f"{bound_ip}:{bound_port}",
                              "udp_ms": round((time.perf_counter() - started) * 1000, 1),
                              "dns_reply_bytes": len(payload)}))
            return 0 if dns_ok else 1
        finally:
            udp.close()
    finally:
        ctl.close()


if __name__ == "__main__":
    raise SystemExit(main())
