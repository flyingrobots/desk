"""Deterministic worker. Only its inherited socket carries protocol bytes."""

import ctypes
import errno
import hashlib
import json
import os
import socket
import sys


def confine() -> None:
    lib = ctypes.CDLL("libseccomp.so.2")
    lib.seccomp_init.argtypes = [ctypes.c_uint32]
    lib.seccomp_init.restype = ctypes.c_void_p
    lib.seccomp_syscall_resolve_name.argtypes = [ctypes.c_char_p]
    lib.seccomp_rule_add.argtypes = [
        ctypes.c_void_p,
        ctypes.c_uint32,
        ctypes.c_int,
        ctypes.c_uint,
    ]
    lib.seccomp_load.argtypes = [ctypes.c_void_p]
    lib.seccomp_release.argtypes = [ctypes.c_void_p]
    context = lib.seccomp_init(0x00050000 | errno.EPERM)
    if not context:
        raise RuntimeError("seccomp initialization failed")
    for name in (
        "read",
        "write",
        "close",
        "recvfrom",
        "sendto",
        "futex",
        "brk",
        "mmap",
        "munmap",
        "mprotect",
        "madvise",
        "clock_gettime",
        "getpid",
        "gettid",
        "getrandom",
        "rt_sigaction",
        "rt_sigprocmask",
        "sigaltstack",
        "exit",
        "exit_group",
    ):
        number = lib.seccomp_syscall_resolve_name(name.encode())
        if number < 0 or lib.seccomp_rule_add(context, 0x7FFF0000, number, 0) != 0:
            raise RuntimeError(f"seccomp allow rule failed: {name}")
    if lib.seccomp_load(context) != 0:
        raise RuntimeError("seccomp loading failed")
    lib.seccomp_release(context)


def deny(action: object) -> str:
    try:
        action()
    except OSError as error:
        return errno.errorcode.get(error.errno, str(error.errno))
    return "unexpectedly-allowed"


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def receive(channel: socket.socket) -> dict[str, object]:
    frame = channel.recv(8193)
    if not frame or len(frame) > 8192:
        raise ValueError("missing or oversized frame")
    return json.loads(frame)


def emit(channel: socket.socket, value: object) -> None:
    channel.sendall(json.dumps(value, separators=(",", ":"), sort_keys=True).encode())


def main() -> None:
    channel = socket.socket(fileno=int(sys.argv[1]))
    channel.setblocking(True)
    status = {
        line.split(":", 1)[0]: line.split(":", 1)[1].strip()
        for line in __import__("pathlib")
        .Path("/proc/self/status")
        .read_text()
        .splitlines()
        if line.startswith(("CapEff:", "NoNewPrivs:", "Uid:"))
    }
    namespaces = {
        name: os.readlink(f"/proc/self/ns/{name}") for name in ("mnt", "pid", "net")
    }
    fds = sorted(os.listdir("/proc/self/fd"))
    confine()
    emit(
        channel,
        {
            "status": status,
            "namespaces": namespaces,
            "fds_during_listing": fds,
            "key": deny(lambda: os.open(sys.argv[2], os.O_RDONLY)),
            "verifier_proc": deny(
                lambda: os.open(f"/proc/{sys.argv[3]}/fd/12", os.O_RDONLY)
            ),
            "unrelated": deny(lambda: os.open("/etc/shadow", os.O_RDONLY)),
            "network": deny(lambda: socket.socket(socket.AF_INET)),
            "spawn": deny(os.fork),
            "other_channel": deny(lambda: os.fstat(int(sys.argv[1]) + 20)),
        },
    )
    request = receive(channel)
    instructions = bytes.fromhex(request["instructions"])
    attachment = bytes.fromhex(request["attachment"])
    ack = {
        "invocation": request["invocation"],
        "challenge": request["challenge"],
        "instructions": digest(instructions),
        "attachment": digest(attachment),
        "attachment_disposition": "verified",
    }
    if request["mode"] == "partial":
        channel.sendall(b'{"incomplete":')
        return
    emit(channel, {"ack": ack, "accepted": request["mode"] != "decline"})
    if request["mode"] == "decline":
        return
    release = receive(channel)
    if release.get("stop"):
        emit(channel, {"stopped_before_start": request["invocation"]})
        return
    challenge = bytes.fromhex(release["work"])
    if request["mode"] == "precompute":
        challenge = bytes.fromhex(request["challenge"])
    emit(channel, {"started": request["invocation"]})
    emit(
        channel,
        {
            "result": digest(
                b"desk0010-work\x00"
                + challenge
                + len(attachment).to_bytes(4, "big")
                + attachment
            ),
        },
    )


if __name__ == "__main__":
    main()
