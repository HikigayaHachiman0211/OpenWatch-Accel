#!/usr/bin/env python3
"""Open one TCP connection through the local Leigod SOCKS5 bridge."""
from __future__ import annotations

import argparse
import ipaddress
import json
import socket
import struct
import time
import urllib.parse


def recv_exact(sock: socket.socket, length: int) -> bytes:
    data = b""
    while len(data) < length:
        part = sock.recv(length - len(data))
        if not part:
            raise ConnectionError("SOCKS5 peer closed the connection")
        data += part
    return data


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--proxy", default="127.0.0.1:17894")
    ap.add_argument("--target", required=True, help="IPv4:port")
    ap.add_argument("--timeout", type=float, default=8.0)
    ap.add_argument("--send-probe", action="store_true")
    args = ap.parse_args()
    proxy_url = urllib.parse.urlsplit(args.proxy if "://" in args.proxy else "socks5://" + args.proxy)
    proxy_host, proxy_port = proxy_url.hostname, proxy_url.port
    if not proxy_host or not proxy_port:
        raise SystemExit("invalid --proxy; expected HOST:PORT or socks5://USER:PASS@HOST:PORT")
    proxy_user = urllib.parse.unquote(proxy_url.username) if proxy_url.username is not None else None
    proxy_pass = urllib.parse.unquote(proxy_url.password) if proxy_url.password is not None else None
    target_host, target_port_s = args.target.rsplit(":", 1)
    target_port = int(target_port_s)
    target_ip = ipaddress.IPv4Address(target_host).packed
    started = time.perf_counter()
    sock = socket.create_connection((proxy_host, int(proxy_port)), timeout=args.timeout)
    try:
        sock.settimeout(args.timeout)
        methods = b"\x00\x02" if proxy_user is not None else b"\x00"
        sock.sendall(bytes((5, len(methods))) + methods)
        greeting = recv_exact(sock, 2)
        if greeting[:1] != b"\x05" or greeting[1] not in methods:
            raise ConnectionError(f"SOCKS5 greeting rejected: {greeting!r}")
        if greeting[1] == 2:
            user_b = (proxy_user or "").encode("utf-8")
            pass_b = (proxy_pass or "").encode("utf-8")
            if not (1 <= len(user_b) <= 255 and len(pass_b) <= 255):
                raise ConnectionError("SOCKS5 username/password length out of range")
            sock.sendall(b"\x01" + bytes((len(user_b),)) + user_b + bytes((len(pass_b),)) + pass_b)
            auth_reply = recv_exact(sock, 2)
            if auth_reply != b"\x01\x00":
                raise ConnectionError(f"SOCKS5 authentication failed (status={auth_reply[1]})")
        sock.sendall(b"\x05\x01\x00\x01" + target_ip + struct.pack("!H", target_port))
        head = recv_exact(sock, 4)
        if head[:2] != b"\x05\x00":
            raise ConnectionError(f"SOCKS5 CONNECT failed: {head!r}")
        if head[3] == 1:
            recv_exact(sock, 6)
        elif head[3] == 4:
            recv_exact(sock, 18)
        elif head[3] == 3:
            recv_exact(sock, recv_exact(sock, 1)[0] + 2)
        elapsed_ms = round((time.perf_counter() - started) * 1000, 1)
        result = {"ok": True, "proxy": f"{proxy_host}:{proxy_port}", "target": args.target, "tcp_ms": elapsed_ms}
        if args.send_probe:
            try:
                sock.sendall(b"\x00")
                result["write_ok"] = True
            except OSError as exc:
                result["write_ok"] = False
                result["write_error"] = str(exc)
        print(json.dumps(result))
        return 0
    finally:
        sock.close()


if __name__ == "__main__":
    raise SystemExit(main())
