#!/usr/bin/env python3
"""Ncast v0.1 reference implementation.

Transport : TLS 1.3 over TCP (confidentiality + integrity of the byte stream).
Identity  : Ed25519 device keys, pinned by application-layer signatures.
Pairing   : 256-bit out-of-band token (QR/text), bound to the receiver's TLS
            certificate fingerprint; proof is HMAC-SHA256 over fresh nonces.
Media     : H.264 Constrained Baseline, carried as MPEG-TS (ffmpeg/libx264).

Normative description: NCAST-SPEC-v0.1.md. Standard library + `cryptography`
and the `ffmpeg` binary only.
"""
import argparse
import base64
import datetime
import hashlib
import hmac
import json
import os
import pathlib
import secrets
import socket
import ssl
import struct
import subprocess
import sys
import threading
import time
from urllib.parse import parse_qs, urlparse

from cryptography import x509
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import ed25519
from cryptography.x509.oid import NameOID

PROTO = 1
DEFAULT_PORT = 47878
NONCE_LEN = 32
CONTROL_MAX = 64 * 1024
MEDIA_MAX = 1024 * 1024
MEDIA_CHUNK = 188 * 64
PAIR_WINDOW_S = 300
PAIR_MAX_ATTEMPTS = 5
T_CONTROL, T_MEDIA = 0, 1
HDR = struct.Struct("!BI")


class NcastError(Exception):
    """Any Ncast failure."""


class ProtocolError(NcastError):
    """Malformed or unexpected wire data."""


class AuthError(NcastError):
    """Identity, pinning, pairing or trust failure."""


def _default_log(msg):
    print(f"[ncast] {msg}", file=sys.stderr, flush=True)


# ---------------------------------------------------------------- identity ---

def _raw_pub(pub):
    return pub.public_bytes(serialization.Encoding.Raw, serialization.PublicFormat.Raw)


def spki_fingerprint(cert_der):
    if not cert_der:
        raise AuthError("peer presented no certificate")
    cert = x509.load_der_x509_certificate(cert_der)
    spki = cert.public_key().public_bytes(
        serialization.Encoding.DER, serialization.PublicFormat.SubjectPublicKeyInfo)
    return hashlib.sha256(spki).hexdigest()


class Identity:
    """Device key, its self-signed TLS certificate, and the peer trust store."""

    def __init__(self, home):
        self.home = pathlib.Path(home)
        self.home.mkdir(parents=True, exist_ok=True, mode=0o700)
        self.key_path = self.home / "identity.key.pem"
        self.cert_path = self.home / "identity.crt.pem"
        self.peers_path = self.home / "peers.json"
        if not self.key_path.exists():
            self._create()
        self.key = serialization.load_pem_private_key(self.key_path.read_bytes(), password=None)
        self.pub = _raw_pub(self.key.public_key())
        self.peers = json.loads(self.peers_path.read_text()) if self.peers_path.exists() else {}

    def _create(self):
        key = ed25519.Ed25519PrivateKey.generate()
        pem = key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                serialization.NoEncryption())
        fd = os.open(self.key_path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, "wb") as f:
            f.write(pem)
        name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "ncast-device")])
        now = datetime.datetime.now(datetime.timezone.utc)
        cert = (x509.CertificateBuilder().subject_name(name).issuer_name(name)
                .public_key(key.public_key()).serial_number(x509.random_serial_number())
                .not_valid_before(now - datetime.timedelta(minutes=5))
                .not_valid_after(now + datetime.timedelta(days=3650))
                .sign(key, None))
        self.cert_path.write_bytes(cert.public_bytes(serialization.Encoding.PEM))

    @property
    def pub_hex(self):
        return self.pub.hex()

    def tls_fingerprint(self):
        cert = x509.load_pem_x509_certificate(self.cert_path.read_bytes())
        return spki_fingerprint(cert.public_bytes(serialization.Encoding.DER))

    def save_peers(self):
        self.peers_path.write_text(json.dumps(self.peers, indent=2, sort_keys=True))


# ------------------------------------------------------------ transcripts ---
# Fixed-length fields (32-byte keys, 32-byte nonces) make concatenation unambiguous.

def _hello_input(nonce_r, recv_pub, send_pub):
    return b"ncast/v1/hello" + nonce_r + recv_pub + send_pub


def _pair_input(nonce_r, recv_pub, send_pub):
    return b"ncast/v1/pair" + nonce_r + recv_pub + send_pub


def _welcome_input(nonce_s, send_pub, recv_pub):
    return b"ncast/v1/welcome" + nonce_s + send_pub + recv_pub


def _verify(pub_raw, sig, data):
    try:
        ed25519.Ed25519PublicKey.from_public_bytes(pub_raw).verify(sig, data)
    except (InvalidSignature, ValueError, TypeError):
        return False
    return True


def _unhex(value, length=None):
    if not isinstance(value, str):
        raise ProtocolError("expected hex string")
    try:
        data = bytes.fromhex(value)
    except ValueError as e:
        raise ProtocolError("bad hex") from e
    if length is not None and len(data) != length:
        raise ProtocolError("bad field length")
    return data


# ---------------------------------------------------------------- framing ---

def _recv_exact(sock, n):
    buf = bytearray()
    while len(buf) < n:
        chunk = sock.recv(n - len(buf))
        if not chunk:
            raise EOFError("peer closed the connection")
        buf += chunk
    return bytes(buf)


def send_frame(sock, ftype, payload):
    limit = CONTROL_MAX if ftype == T_CONTROL else MEDIA_MAX
    if len(payload) > limit:
        raise ProtocolError("frame too large")
    sock.sendall(HDR.pack(ftype, len(payload)) + payload)


def recv_frame(sock, allow_media=True):
    ftype, length = HDR.unpack(_recv_exact(sock, HDR.size))
    if ftype == T_CONTROL:
        limit = CONTROL_MAX
    elif ftype == T_MEDIA and allow_media:
        limit = MEDIA_MAX
    else:
        raise ProtocolError(f"unexpected frame type {ftype}")
    if length > limit:
        raise ProtocolError("frame length exceeds limit")
    return ftype, _recv_exact(sock, length)


def _parse_control(payload):
    try:
        msg = json.loads(payload)
    except ValueError as e:
        raise ProtocolError("invalid JSON") from e
    if not isinstance(msg, dict) or not isinstance(msg.get("type"), str):
        raise ProtocolError("missing message type")
    return msg


def send_msg(sock, obj):
    send_frame(sock, T_CONTROL, json.dumps(obj, sort_keys=True, separators=(",", ":")).encode())


def recv_msg(sock):
    _, payload = recv_frame(sock, allow_media=False)
    return _parse_control(payload)


# ------------------------------------------------------------------ TLS ------

def _server_context(identity):
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.load_cert_chain(str(identity.cert_path), str(identity.key_path))
    return ctx


def _client_context():
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    # Authentication is done by fingerprint pinning + signatures, not by a CA.
    ctx.check_hostname = False
    ctx.verify_mode = ssl.CERT_NONE
    return ctx


def _small_int(v):
    return v if isinstance(v, int) and not isinstance(v, bool) and 0 < v <= 8192 else 0


# ----------------------------------------------------------------- receiver --

class Receiver:
    """Serves one connection at a time. Nothing is accepted without a session consent."""

    def __init__(self, identity, *, bind="127.0.0.1", port=DEFAULT_PORT, name="ncast-receiver",
                 out_path=None, accept=None, log=None):
        self.identity = identity
        self.name = name
        self.out_path = out_path
        self.accept = accept or (lambda info: False)
        self.log = log or _default_log
        self.pairing = None
        self._lock = threading.Lock()
        self._ctx = _server_context(identity)
        self._sock = socket.create_server((bind, port))
        self.port = self._sock.getsockname()[1]
        self._closed = False

    def enable_pairing(self, advertise_host):
        """Open a single one-time pairing window and return the ncast:// token."""
        secret = secrets.token_bytes(32)
        with self._lock:
            self.pairing = {"secret": secret, "expires": time.time() + PAIR_WINDOW_S, "attempts": 0}
        s32 = base64.b32encode(secret).decode().rstrip("=")
        return (f"ncast://pair?v={PROTO}&fp={self.identity.tls_fingerprint()}"
                f"&s={s32}&h={advertise_host}:{self.port}")

    def _open_pairing(self):
        with self._lock:
            p = self.pairing
            if p and time.time() < p["expires"] and p["attempts"] < PAIR_MAX_ATTEMPTS:
                return p
            self.pairing = None
            return None

    def _pairing_failed(self):
        with self._lock:
            if self.pairing:
                self.pairing["attempts"] += 1

    def _pairing_done(self):
        with self._lock:
            self.pairing = None

    def serve_forever(self):
        while not self._closed:
            try:
                raw, addr = self._sock.accept()
            except OSError:
                return
            self._handle(raw, addr)

    def close(self):
        self._closed = True
        self._sock.close()

    def _handle(self, raw, addr):
        raw.settimeout(15)
        try:
            s = self._ctx.wrap_socket(raw, server_side=True)
        except (ssl.SSLError, OSError) as e:
            raw.close()
            self.log(f"TLS handshake failed from {addr[0]}: {e}")
            return
        try:
            with s:
                self._session(s, addr)
        except (NcastError, EOFError, OSError, ssl.SSLError, ValueError) as e:
            self.log(f"session from {addr[0]} ended: {e}")

    def _refuse(self, s, reason, addr):
        try:
            send_msg(s, {"type": "error", "reason": reason})
        except OSError:
            pass
        self.log(f"refused {addr[0]}: {reason}")

    def _session(self, s, addr):
        me = self.identity
        nonce_r = secrets.token_bytes(NONCE_LEN)
        send_msg(s, {"type": "challenge", "v": PROTO, "pub": me.pub_hex,
                     "name": self.name, "nonce": nonce_r.hex()})

        hello = recv_msg(s)
        try:
            if hello.get("v") != PROTO or hello["type"] != "hello":
                raise ProtocolError("bad hello")
            peer_pub = _unhex(hello.get("pub"), 32)
            nonce_s = _unhex(hello.get("nonce"), NONCE_LEN)
            sig = _unhex(hello.get("sig"))
            peer_name = str(hello.get("name", ""))[:64]
        except ProtocolError:
            return self._refuse(s, "malformed", addr)

        if not _verify(peer_pub, sig, _hello_input(nonce_r, me.pub, peer_pub)):
            return self._refuse(s, "bad-signature", addr)

        peer_hex = peer_pub.hex()
        paired = False
        if "pair" in hello:
            try:
                mac = _unhex(hello["pair"], 32)
            except ProtocolError:
                return self._refuse(s, "malformed", addr)
            p = self._open_pairing()
            if p is None:
                return self._refuse(s, "pairing-closed", addr)
            want = hmac.new(p["secret"], _pair_input(nonce_r, me.pub, peer_pub),
                            hashlib.sha256).digest()
            if not hmac.compare_digest(mac, want):
                self._pairing_failed()
                return self._refuse(s, "bad-pairing-token", addr)
            self._pairing_done()
            me.peers[peer_hex] = {"name": peer_name, "role": "sender", "paired_at": int(time.time())}
            me.save_peers()
            paired = True
            self.log(f"paired with {peer_name or 'sender'} ({peer_hex[:12]})")
        elif peer_hex not in me.peers:
            return self._refuse(s, "untrusted", addr)

        sig_r = me.key.sign(_welcome_input(nonce_s, peer_pub, me.pub))
        send_msg(s, {"type": "welcome", "v": PROTO, "pub": me.pub_hex, "name": self.name,
                     "sig": sig_r.hex(), "paired": paired})

        msg = recv_msg(s)
        if msg["type"] != "open":
            return self._refuse(s, "expected-open", addr)
        info = {"peer": peer_name, "addr": addr[0], "mode": msg.get("mode"),
                "codec": msg.get("codec"), "width": _small_int(msg.get("width")),
                "height": _small_int(msg.get("height")), "fps": _small_int(msg.get("fps")),
                "title": str(msg.get("title", ""))[:128]}
        if info["mode"] != "media" or info["codec"] != "h264":
            send_msg(s, {"type": "reject", "reason": "unsupported"})
            return
        if not self.accept(info):
            send_msg(s, {"type": "reject", "reason": "declined"})
            self.log(f"declined session from {peer_name or addr[0]}")
            return
        send_msg(s, {"type": "accept"})
        self.log(f"CASTING from {peer_name or addr[0]} ({info['width']}x{info['height']}"
                 f"@{info['fps']}). The sender must send stop, or Ctrl+C here.")
        s.settimeout(60)
        self._receive_media(s)

    def _receive_media(self, s):
        out = open(self.out_path, "wb") if self.out_path else None
        total = 0
        try:
            while True:
                ftype, payload = recv_frame(s)
                if ftype == T_MEDIA:
                    total += len(payload)
                    if out:
                        out.write(payload)
                    continue
                ctl = _parse_control(payload)
                if ctl["type"] == "stop":
                    break
                raise ProtocolError(f"unexpected control {ctl['type']!r} during media")
        finally:
            if out:
                out.close()
        self.log(f"session ended, {total} media bytes received")


# ------------------------------------------------------------------ sender ---

def parse_token(url):
    u = urlparse(url)
    if u.scheme != "ncast" or u.netloc != "pair":
        raise ValueError("not an ncast pairing token")
    q = parse_qs(u.query)
    if q.get("v") != [str(PROTO)]:
        raise ValueError("unsupported token version")
    fp = q["fp"][0]
    if len(fp) != 64:
        raise ValueError("bad fingerprint")
    s32 = q["s"][0].upper()
    secret = base64.b32decode(s32 + "=" * (-len(s32) % 8))
    if len(secret) != 32:
        raise ValueError("bad pairing secret")
    host, _, port = q["h"][0].rpartition(":")
    return host.strip("[]"), int(port), fp, secret


def encoder_command(source, width, height, fps, duration=None):
    if source == "test":
        dur = f":duration={duration}" if duration else ""
        src = ["-re", "-f", "lavfi", "-i", f"testsrc2=size={width}x{height}:rate={fps}{dur}"]
    elif source.startswith("file:"):
        src = ["-re", "-i", source[5:]]
    elif source == "x11":
        src = ["-f", "x11grab", "-framerate", str(fps), "-video_size", f"{width}x{height}",
               "-i", os.environ.get("DISPLAY", ":0")]
    else:
        raise ValueError(f"unknown source {source!r} (use test, file:PATH or x11)")
    return ["ffmpeg", "-hide_banner", "-loglevel", "error", *src,
            "-vf", f"scale={width}:{height},format=yuv420p",
            "-c:v", "libx264", "-profile:v", "baseline", "-preset", "veryfast",
            "-tune", "zerolatency", "-g", str(fps * 2),
            "-b:v", "3M", "-maxrate", "3M", "-bufsize", "6M",
            "-f", "mpegts", "pipe:1"]


def _pump(sock, cmd):
    try:
        proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    except FileNotFoundError as e:
        raise NcastError("ffmpeg is not installed") from e
    sent = 0
    try:
        fd = proc.stdout.fileno()
        while True:
            chunk = os.read(fd, MEDIA_CHUNK)
            if not chunk:
                break
            send_frame(sock, T_MEDIA, chunk)
            sent += len(chunk)
    except BaseException:
        proc.kill()
        proc.wait()
        raise
    finally:
        proc.stdout.close()
    err = proc.stderr.read()
    rc = proc.wait()
    proc.stderr.close()
    if rc != 0:
        raise NcastError(f"encoder failed ({rc}): {err.decode(errors='replace').strip()}")
    return sent


def cast(identity, *, host, port, source, width=1280, height=720, fps=30, duration=None,
         title="", name="ncast-sender", pinned_fp=None, pair_secret=None, expect_pub=None,
         log=None):
    """Connect, authenticate, open a media session and stream. Returns media bytes sent."""
    log = log or _default_log
    # Never disclose a first-pair proof before authenticating the TLS endpoint.
    if pair_secret is not None and (not isinstance(pinned_fp, str) or
                                    len(pinned_fp) != 64 or
                                    any(c not in "0123456789abcdef" for c in pinned_fp)):
        raise AuthError("pairing requires a valid out-of-band pinned fingerprint")
    raw = socket.create_connection((host, port), timeout=15)
    try:
        s = _client_context().wrap_socket(raw)
    except (ssl.SSLError, OSError):
        raw.close()
        raise
    with s:
        peer_cert = s.getpeercert(binary_form=True)
        tls_fp = spki_fingerprint(peer_cert)
        if pinned_fp and tls_fp != pinned_fp:
            raise AuthError("receiver certificate does not match the pinned fingerprint")

        chal = recv_msg(s)
        if chal.get("type") != "challenge" or chal.get("v") != PROTO:
            raise ProtocolError("expected challenge")
        recv_pub = _unhex(chal.get("pub"), 32)
        tls_key = x509.load_der_x509_certificate(peer_cert).public_key()
        if not isinstance(tls_key, ed25519.Ed25519PublicKey) or _raw_pub(tls_key) != recv_pub:
            raise AuthError("receiver challenge identity does not match TLS key")
        nonce_r = _unhex(chal.get("nonce"), NONCE_LEN)
        if expect_pub and recv_pub != expect_pub:
            raise AuthError("receiver identity does not match the trusted record")

        known = identity.peers.get(recv_pub.hex())
        if pair_secret is None and (known is None or known.get("tls_fp") != tls_fp):
            raise AuthError("receiver is not paired with this sender; use a pairing token")

        nonce_s = secrets.token_bytes(NONCE_LEN)
        hello = {"type": "hello", "v": PROTO, "pub": identity.pub_hex, "name": name,
                 "nonce": nonce_s.hex(),
                 "sig": identity.key.sign(_hello_input(nonce_r, recv_pub, identity.pub)).hex()}
        if pair_secret is not None:
            hello["pair"] = hmac.new(pair_secret, _pair_input(nonce_r, recv_pub, identity.pub),
                                     hashlib.sha256).hexdigest()
        send_msg(s, hello)

        reply = recv_msg(s)
        if reply.get("type") == "error":
            raise AuthError(f"receiver refused: {reply.get('reason')}")
        if reply.get("type") != "welcome":
            raise ProtocolError("expected welcome")
        if _unhex(reply.get("pub"), 32) != recv_pub:
            raise AuthError("welcome identity mismatch")
        if not _verify(recv_pub, _unhex(reply.get("sig")),
                       _welcome_input(nonce_s, identity.pub, recv_pub)):
            raise AuthError("receiver signature is invalid")

        if pair_secret is not None:
            identity.peers[recv_pub.hex()] = {
                "name": str(reply.get("name", ""))[:64], "role": "receiver", "tls_fp": tls_fp,
                "host": host, "port": port, "paired_at": int(time.time())}
            identity.save_peers()
            log(f"paired with {reply.get('name', 'receiver')}")

        s.settimeout(30)
        send_msg(s, {"type": "open", "v": PROTO, "mode": "media", "codec": "h264",
                     "width": width, "height": height, "fps": fps, "title": title[:128]})
        reply = recv_msg(s)
        if reply.get("type") == "reject":
            raise NcastError(f"receiver declined: {reply.get('reason')}")
        if reply.get("type") != "accept":
            raise ProtocolError("expected accept")

        log(f"streaming {source} as H.264 {width}x{height}@{fps}")
        sent = _pump(s, encoder_command(source, width, height, fps, duration))
        send_msg(s, {"type": "stop"})
        return sent


# --------------------------------------------------------------------- CLI ---

def prompt_accept(info):
    print(f"\n*** {info['peer'] or 'a sender'} ({info['addr']}) wants to cast "
          f"{info['title'] or 'media'} {info['width']}x{info['height']}@{info['fps']} ***",
          file=sys.stderr)
    return input("Accept? [y/N] ").strip().lower() == "y"


def _find_receiver(identity, prefix):
    hits = [(k, v) for k, v in identity.peers.items()
            if v.get("role") == "receiver" and k.startswith(prefix.lower())]
    if len(hits) != 1:
        raise NcastError(f"peer {prefix!r} matched {len(hits)} paired receivers")
    return hits[0]


def main(argv=None):
    p = argparse.ArgumentParser(prog="ncast", description="Ncast v0.1 reference")
    p.add_argument("--home", default=os.environ.get("NCAST_HOME", os.path.expanduser("~/.config/ncast")))
    sub = p.add_subparsers(dest="cmd", required=True)

    sub.add_parser("identity", help="print this device's public key and TLS fingerprint")

    r = sub.add_parser("receive", help="receive casts")
    r.add_argument("--bind", default="127.0.0.1", help="listen address (use a LAN/ZeroTier address deliberately)")
    r.add_argument("--port", type=int, default=DEFAULT_PORT)
    r.add_argument("--name", default=socket.gethostname())
    r.add_argument("--advertise", help="host the sender should dial (defaults to --bind)")
    r.add_argument("--pair", action="store_true", help="open a one-time pairing window and print a token")
    r.add_argument("--out", default="received.ts", help="write received MPEG-TS here")
    r.add_argument("--accept-all", action="store_true",
                   help="accept every session without asking (testing only)")

    s = sub.add_parser("send", help="cast to a receiver")
    g = s.add_mutually_exclusive_group(required=True)
    g.add_argument("--token", help="ncast:// pairing token (first connection)")
    g.add_argument("--peer", help="public-key prefix of an already paired receiver")
    s.add_argument("--source", default="test", help="test | file:PATH | x11")
    s.add_argument("--width", type=int, default=1280)
    s.add_argument("--height", type=int, default=720)
    s.add_argument("--fps", type=int, default=30)
    s.add_argument("--duration", type=float, help="seconds (test source only)")
    s.add_argument("--title", default="")
    s.add_argument("--name", default=socket.gethostname())

    args = p.parse_args(argv)
    identity = Identity(args.home)

    if args.cmd == "identity":
        print(f"public key : {identity.pub_hex}")
        print(f"tls pin    : {identity.tls_fingerprint()}")
        return 0

    if args.cmd == "receive":
        recv = Receiver(identity, bind=args.bind, port=args.port, name=args.name,
                        out_path=args.out,
                        accept=(lambda info: True) if args.accept_all else prompt_accept)
        if args.accept_all:
            _default_log("WARNING: --accept-all accepts every session without consent")
        if args.pair:
            token = recv.enable_pairing(args.advertise or args.bind)
            print(f"Pairing token (valid {PAIR_WINDOW_S}s, one use):\n{token}", flush=True)
        _default_log(f"listening on {args.bind}:{recv.port}")
        try:
            recv.serve_forever()
        except KeyboardInterrupt:
            recv.close()
        return 0

    try:
        if args.token:
            host, port, fp, secret = parse_token(args.token)
            cast(identity, host=host, port=port, source=args.source, width=args.width,
                 height=args.height, fps=args.fps, duration=args.duration, title=args.title,
                 name=args.name, pinned_fp=fp, pair_secret=secret)
        else:
            pub, rec = _find_receiver(identity, args.peer)
            cast(identity, host=rec["host"], port=rec["port"], source=args.source,
                 width=args.width, height=args.height, fps=args.fps, duration=args.duration,
                 title=args.title, name=args.name, pinned_fp=rec["tls_fp"],
                 expect_pub=bytes.fromhex(pub))
    except NcastError as e:
        _default_log(f"failed: {e}")
        return 1
    except (OSError, ValueError) as e:
        _default_log(f"failed: {e}")
        return 1
    _default_log("cast finished")
    return 0


if __name__ == "__main__":
    sys.exit(main())
