#!/usr/bin/env python3
"""Read the active Leigod node credentials from the local SDK process.

Run this from an elevated terminal while the official Leigod client is
accelerating a game.  Nothing is written to the game or accelerator files.
The extracted values are short-lived node credentials and are treated as
secrets by the controller.
"""
from __future__ import annotations

import argparse
import ctypes as C
import ctypes.wintypes as W
import ipaddress
import json
import re
import sys
from datetime import datetime, timezone

PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_VM_READ = 0x0010
MEM_COMMIT = 0x1000
PAGE_NOACCESS = 0x01
PAGE_GUARD = 0x100
READABLE = {0x02, 0x04, 0x08, 0x20, 0x40, 0x80}


class PROCESSENTRY32W(C.Structure):
    _fields_ = [
        ("dwSize", W.DWORD),
        ("cntUsage", W.DWORD),
        ("th32ProcessID", W.DWORD),
        ("th32DefaultHeapID", C.c_void_p),
        ("th32ModuleID", W.DWORD),
        ("cntThreads", W.DWORD),
        ("th32ParentProcessID", W.DWORD),
        ("pcPriClassBase", W.LONG),
        ("dwFlags", W.DWORD),
        ("szExeFile", W.WCHAR * 260),
    ]


class MEMORY_BASIC_INFORMATION64(C.Structure):
    _fields_ = [
        ("BaseAddress", C.c_ulonglong),
        ("AllocationBase", C.c_ulonglong),
        ("AllocationProtect", W.DWORD),
        ("align1", W.DWORD),
        ("RegionSize", C.c_ulonglong),
        ("State", W.DWORD),
        ("Protect", W.DWORD),
        ("Type", W.DWORD),
        ("align2", W.DWORD),
    ]


k32 = C.WinDLL("kernel32", use_last_error=True)
k32.CreateToolhelp32Snapshot.argtypes = [W.DWORD, W.DWORD]
k32.CreateToolhelp32Snapshot.restype = W.HANDLE
k32.Process32FirstW.argtypes = [W.HANDLE, C.POINTER(PROCESSENTRY32W)]
k32.Process32FirstW.restype = W.BOOL
k32.Process32NextW.argtypes = [W.HANDLE, C.POINTER(PROCESSENTRY32W)]
k32.Process32NextW.restype = W.BOOL
k32.OpenProcess.argtypes = [W.DWORD, W.BOOL, W.DWORD]
k32.OpenProcess.restype = W.HANDLE
k32.VirtualQueryEx.argtypes = [W.HANDLE, C.c_void_p, C.c_void_p, C.c_size_t]
k32.VirtualQueryEx.restype = C.c_size_t
k32.ReadProcessMemory.argtypes = [
    W.HANDLE,
    C.c_void_p,
    C.c_void_p,
    C.c_size_t,
    C.POINTER(C.c_size_t),
]
k32.ReadProcessMemory.restype = W.BOOL
k32.CloseHandle.argtypes = [W.HANDLE]


def sdk_pids() -> list[int]:
    snap = k32.CreateToolhelp32Snapshot(0x2, 0)
    if snap == W.HANDLE(-1).value:
        raise OSError(C.get_last_error(), "CreateToolhelp32Snapshot failed")
    result: list[int] = []
    entry = PROCESSENTRY32W()
    entry.dwSize = C.sizeof(entry)
    try:
        ok = k32.Process32FirstW(snap, C.byref(entry))
        while ok:
            if entry.szExeFile.lower() == "leishensdk.exe":
                result.append(int(entry.th32ProcessID))
            ok = k32.Process32NextW(snap, C.byref(entry))
    finally:
        k32.CloseHandle(snap)
    return result


FIELD_RE = {
    "line_user": re.compile(rb'"line_user"\s*:\s*"([^"\\\r\n]{8,256})"'),
    "line_token": re.compile(rb'"line_token"\s*:\s*"([^"\\\r\n]{8,2048})"'),
    "speed_ip": re.compile(rb'"speed_ip"\s*:\s*"([^"\\\r\n]{3,64})"'),
    "node_port": re.compile(rb'"node_port"\s*:\s*(\d{1,5})'),
    "port": re.compile(rb'"port"\s*:\s*(\d{1,5})'),
}
S5_RE = re.compile(rb"s5://([^:@/\s]{1,256}):([^@/\s]{1,2048})@([0-9.]+):(\d{1,5})")


def valid_ip(value: str) -> bool:
    try:
        ipaddress.IPv4Address(value)
        return True
    except ValueError:
        return False


def parse_fields(data: bytes, base: int = 0) -> list[dict]:
    """Return node candidates from one memory chunk (also used by selftest)."""
    found: dict[str, list[tuple[int, str]]] = {k: [] for k in FIELD_RE}
    for key, pattern in FIELD_RE.items():
        for m in pattern.finditer(data):
            found[key].append((m.start(), m.group(1).decode("ascii", "ignore")))

    candidates: list[dict] = []
    tokens = found["line_token"]
    spares = [(pos, ip) for pos, ip in found["speed_ip"] if valid_ip(ip)]
    for tpos, token in tokens:
        users = [(abs(p - tpos), u) for p, u in found["line_user"] if abs(p - tpos) < 512 * 1024]
        ips = [(abs(p - tpos), ip) for p, ip in spares if abs(p - tpos) < 512 * 1024]
        if not users or not ips:
            continue
        _, user = min(users)
        _, ip = min(ips)
        # Only the SOCKS relay port belongs to this credential tuple.  The SDK
        # also stores an unrelated "port":1443 control/RPC port near the token;
        # pairing that value with line_user/line_token makes the relay reject
        # the handshake.  Use the explicit node_port field, or the documented
        # default when the memory layout does not retain it next to the token.
        ports = [(abs(p - tpos), int(v)) for p, v in found["node_port"] if abs(p - tpos) < 512 * 1024]
        port = min(ports)[1] if ports else 5438
        if not 1 <= port <= 65535:
            port = 5438
        candidates.append(
            {
                "ip": ip,
                "port": port,
                "user": user,
                "token": token,
                "spares": [],
                "memory_offset": hex(base + tpos),
            }
        )

    for m in S5_RE.finditer(data):
        user, token, ip, port = (x.decode("ascii", "ignore") for x in m.groups())
        if valid_ip(ip) and 1 <= int(port) <= 65535:
            candidates.append(
                {
                    "ip": ip,
                    "port": int(port),
                    "user": user,
                    "token": token,
                    "spares": [],
                    "memory_offset": hex(base + m.start()),
                }
            )
    return candidates


def scan_pid(pid: int) -> tuple[list[dict], list[str]]:
    notes: list[str] = []
    handle = k32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
    if not handle:
        err = C.get_last_error()
        raise PermissionError(
            f"OpenProcess({pid}) failed with Windows error {err}. "
            "Run this tool from an administrator terminal."
        )
    candidates: list[dict] = []
    try:
        address = 0
        mbi = MEMORY_BASIC_INFORMATION64()
        while address < 0x7FFFFFFFFFFF:
            if not k32.VirtualQueryEx(handle, C.c_void_p(address), C.byref(mbi), C.sizeof(mbi)):
                break
            base = int(mbi.BaseAddress)
            size = int(mbi.RegionSize)
            readable = (
                mbi.State == MEM_COMMIT
                and (mbi.Protect & 0xFF) in READABLE
                and not (mbi.Protect & (PAGE_GUARD | PAGE_NOACCESS))
            )
            if readable and 0 < size <= 0x40000000:
                chunk_size = 2 * 1024 * 1024
                overlap = 64 * 1024
                pos = 0
                while pos < size:
                    length = min(chunk_size, size - pos)
                    buf = C.create_string_buffer(length)
                    got = C.c_size_t(0)
                    if k32.ReadProcessMemory(
                        handle, C.c_void_p(base + pos), buf, length, C.byref(got)
                    ) and got.value:
                        data = buf.raw[: got.value]
                        if b"line_user" in data or b"line_token" in data or b"s5://" in data:
                            candidates.extend(parse_fields(data, base + pos))
                    if pos + length >= size:
                        break
                    pos += chunk_size - overlap
            nxt = base + size
            if nxt <= address:
                break
            address = nxt
    finally:
        k32.CloseHandle(handle)
    return candidates, notes


def dedupe(candidates: list[dict], pid: int) -> list[dict]:
    unique: dict[tuple, dict] = {}
    for c in candidates:
        key = (c["ip"], c["port"], c["user"], c["token"])
        if key not in unique:
            c = dict(c)
            c["source_pid"] = pid
            c["obtained_at"] = datetime.now(timezone.utc).isoformat()
            unique[key] = c
    # Nearby node IPs are useful failover candidates, but only the credentials
    # tied to the primary response are emitted.
    for c in unique.values():
        extras = [f"{x['ip']}:{x['port']}" for x in unique.values() if x is not c]
        c["spares"] = list(dict.fromkeys(extras))[:8]
    return list(unique.values())


def selftest() -> int:
    sample = (
        b'{"code":0,"data":{"line_user":"user_12345678",'
        b'"line_token":"token_abcdefghijk","speed_ip":"1.2.3.4",'
        b'"node_port":5438}}'
    )
    test = parse_fields(sample)
    assert len(test) == 1, test
    assert test[0]["user"] == "user_12345678", test
    assert test[0]["token"] == "token_abcdefghijk", test
    assert test[0]["ip"] == "1.2.3.4" and test[0]["port"] == 5438, test
    test2 = parse_fields(b"s5://user_12345678:token_abcdefghijk@5.6.7.8:5439")
    assert len(test2) == 1 and test2[0]["port"] == 5439, test2
    without_node_port = (
        b'{"port":1443,"line_user":"user_12345678",'
        b'"line_token":"token_abcdefghijk","speed_ip":"1.2.3.4"}'
    )
    test3 = parse_fields(without_node_port)
    assert len(test3) == 1 and test3[0]["port"] == 5438, test3
    print("selftest ok: JSON fields and s5:// URL parsed")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true", help="emit credentials JSON")
    ap.add_argument("--pid", type=int, action="append", help="scan only this SDK PID")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    if sys.platform != "win32":
        print("This extractor requires Windows.", file=sys.stderr)
        return 2

    pids = args.pid or sdk_pids()
    if not pids:
        print("leishenSdk.exe is not running. Start Leigod acceleration first.", file=sys.stderr)
        return 4
    all_candidates: list[dict] = []
    errors: list[str] = []
    for pid in pids:
        try:
            found, notes = scan_pid(pid)
            all_candidates.extend(dedupe(found, pid))
        except PermissionError as exc:
            errors.append(str(exc))
    if not all_candidates:
        detail = " | ".join(errors) if errors else "no line_user/line_token/speed_ip tuple found"
        print(f"No usable Leigod node credentials: {detail}", file=sys.stderr)
        return 3
    candidates = sorted(
        all_candidates,
        key=lambda c: (c["port"] != 5438, c["obtained_at"]),
        reverse=False,
    )
    if args.json:
        print(json.dumps(candidates, ensure_ascii=True))
    else:
        for i, c in enumerate(candidates):
            print(
                f"[{i}] {c['ip']}:{c['port']} pid={c['source_pid']} "
                f"user={c['user'][:4]}... token=({len(c['token'])} chars)"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
