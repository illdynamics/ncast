#!/usr/bin/env python3
"""Mandatory native interop qualification.

Starts independent `ncast-recv` and `ncast-send` processes, performs a real
Ed25519 pairing/authentication handshake over TCP, and requires the receiver to
decode changing video plus Opus audio. Negative cases prove that bad pairing
secrets, untrusted identities, wrong fingerprints and consent denial cannot
start media.
"""
import base64
import json
import os
import queue
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.environ.get("NCAST_BIN_DIR", os.path.join(ROOT, "target", "debug"))
EXE = ".exe" if os.name == "nt" else ""
RECV = os.path.join(BIN, "ncast-recv" + EXE)
SEND = os.path.join(BIN, "ncast-send" + EXE)


class Proc:
    def __init__(self, name, args, token=None):
        self.name = name
        self.lines = queue.Queue()
        self.all = []
        self.proc = subprocess.Popen(
            args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=subprocess.PIPE, text=True, bufsize=1
        )
        self.stderr = []
        self.stdout_thread = threading.Thread(target=self._pump, daemon=True)
        self.stderr_thread = threading.Thread(target=self._pump_stderr, daemon=True)
        self.stdout_thread.start()
        self.stderr_thread.start()
        if token is not None:
            self.proc.stdin.write(token + "\n")
        self.proc.stdin.close()

    def _pump_stderr(self):
        for line in self.proc.stderr:
            self.stderr.append(line)

    def _pump(self):
        for line in self.proc.stdout:
            line = line.rstrip("\n")
            self.all.append(line)
            self.lines.put(line)

    def wait_for(self, prefix, timeout=20.0):
        deadline = time.time() + timeout
        while time.time() < deadline:
            try:
                line = self.lines.get(timeout=0.2)
            except queue.Empty:
                continue
            print(f"  [{self.name}] " + ("TOKEN [redacted]" if line.startswith("TOKEN ") else line))
            if line == prefix:
                return ""
            if line.startswith(prefix + " "):
                return line[len(prefix) + 1 :]
        raise RuntimeError(f"{self.name}: timed out waiting for {prefix}")

    def result(self):
        for line in self.all:
            if line.startswith("RESULT "):
                return json.loads(line[len("RESULT ") :])
        return None

    def finish(self, timeout=40):
        try:
            code = self.proc.wait(timeout=timeout)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            code = self.proc.wait()
        self.stdout_thread.join()
        self.stderr_thread.join()
        return code, "".join(self.stderr)


def tamper_secret(token):
    parts = token.split("&")
    out = []
    for part in parts:
        if part.startswith("s="):
            random_secret = base64.b32encode(os.urandom(32)).decode().rstrip("=")
            out.append("s=" + random_secret)
        else:
            out.append(part)
    return "&".join(out)


def receiver_args(codec, home, extra, accept=True):
    args = [
        RECV,
        "--listen",
        "127.0.0.1:0",
        "--home",
        home,
        "--codec",
        codec,
        "--seconds",
        "30",
        "--wait-for-sender-stop",
        "--json",
    ]
    if accept:
        args.append("--accept")
    return args + extra


def sender_args(addr, home, codec, audio, extra):
    return [
        SEND,
        "--connect",
        addr,
        "--home",
        home,
        "--codec",
        codec,
        "--audio",
        audio,
        "--seconds",
        "6",
        "--json",
    ] + extra


def run_case(name, codec, audio, mode, expect_success, receiver_extra=None):
    print(f"\n=== {name} ===")
    receiver_extra = receiver_extra or []
    recv_home = tempfile.mkdtemp(prefix="ncast-recv-home-")
    send_home = tempfile.mkdtemp(prefix="ncast-send-home-")
    receiver = Proc("recv", receiver_args(codec, recv_home, receiver_extra, accept=not any(
        a in ("--deny", "--no-pairing") for a in receiver_extra
    )))
    addr = receiver.wait_for("LISTEN")
    identity = receiver.wait_for("IDENTITY")

    token = None
    if "--no-pairing" in receiver_extra:
        receiver.wait_for("NO_PAIRING")
    else:
        token = receiver.wait_for("TOKEN")

    input_token = None
    if mode == "token":
        sender_extra = ["--token-stdin"]
        input_token = token
    elif mode == "tampered":
        sender_extra = ["--token-stdin"]
        input_token = tamper_secret(token)
    elif mode == "untrusted":
        sender_extra = ["--expect", identity]
    elif mode == "wrong-fingerprint":
        sender_extra = ["--token-stdin", "--expect", "00" * 32]
        input_token = token
    else:
        raise RuntimeError(f"unknown mode {mode}")

    sender = Proc("send", sender_args(addr, send_home, codec, audio, sender_extra), token=input_token)
    recv_code, recv_err = receiver.finish()
    send_code, send_err = sender.finish()
    recv_result = receiver.result()
    send_result = sender.result()
    print(f"  exit codes: sender={send_code} receiver={recv_code}")
    if send_err.strip():
        print(f"  sender stderr: {send_err.strip()[:500]}")
    if recv_err.strip():
        print(f"  receiver stderr: {recv_err.strip()[:500]}")

    if expect_success:
        assert send_code == 0, f"sender failed: {send_err[-1200:]}"
        assert recv_code == 0, f"receiver failed: {recv_err[-1200:]}"
        assert recv_result, "receiver printed no RESULT"
        assert recv_result["authenticated"] is True
        assert recv_result["paired"] is True
        assert recv_result["transcript_verified"] is True
        assert recv_result["media_ready"] is True
        media = recv_result["media"]
        assert media["video_buffers"] >= 100, media
        assert media["changed_frames"] >= 10, media
        if audio != "none":
            assert media["audio_buffers"] > 0, media
        assert media["failed"] is False, media
        assert send_result and send_result["transcript_verified"] is True, send_result
        print(
            f"  PASS {codec}: video={media['video_buffers']} changed={media['changed_frames']} "
            f"audio={media['audio_buffers']} bytes={media['audio_bytes']} "
            f"{media['width']}x{media['height']}"
        )
    else:
        assert send_code != 0, "sender unexpectedly succeeded"
        assert recv_code != 0, "receiver unexpectedly succeeded"
        print(f"  PASS reject: sender exit={send_code} receiver exit={recv_code}")


def main():
    for path in (RECV, SEND):
        if not os.path.exists(path):
            print(f"missing binary: {path}; run cargo build first", file=sys.stderr)
            return 2

    run_case("VP8 + Opus sender -> receiver", "vp8", "test", "token", True)
    run_case("H.264 + Opus sender -> receiver", "h264", "test", "token", True)
    run_case(
        "VP8 video-only sender -> receiver",
        "vp8",
        "none",
        "token",
        True,
        ["--no-require-audio"],
    )
    run_case("wrong pairing secret is rejected", "vp8", "test", "tampered", False)
    run_case(
        "untrusted identity without token is rejected",
        "vp8",
        "test",
        "untrusted",
        False,
        ["--no-pairing"],
    )
    run_case(
        "wrong receiver fingerprint is rejected",
        "vp8",
        "test",
        "wrong-fingerprint",
        False,
    )
    run_case(
        "receiver consent denial is rejected",
        "vp8",
        "test",
        "token",
        False,
        ["--deny"],
    )
    print("\nALL NATIVE INTEROP CASES PASSED")
    return 0


if __name__ == "__main__":
    sys.exit(main())
