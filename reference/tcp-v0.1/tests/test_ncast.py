"""Ncast v0.1 tests: wire format, pairing, authentication, replay, pinning, media."""
import json
import os
import pathlib
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent.parent))
import ncast  # noqa: E402

HAS_FFMPEG = shutil.which("ffmpeg") is not None and shutil.which("ffprobe") is not None


def _quiet(_msg):
    pass


class Base(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.root = pathlib.Path(self._tmp.name)

    def receiver(self, accept=lambda info: True, out=None, name="test-recv"):
        ident = ncast.Identity(self.root / f"recv-{len(list(self.root.iterdir()))}")
        r = ncast.Receiver(ident, bind="127.0.0.1", port=0, name=name, out_path=out,
                           accept=accept, log=_quiet)
        threading.Thread(target=r.serve_forever, daemon=True).start()
        self.addCleanup(r.close)
        return r

    def sender(self):
        return ncast.Identity(self.root / f"send-{len(list(self.root.iterdir()))}")

    def raw_client(self, port):
        raw = socket.create_connection(("127.0.0.1", port), timeout=5)
        s = ncast._client_context().wrap_socket(raw)
        self.addCleanup(s.close)
        return s

    def raw_hello(self, recv, ident, sign_nonce=None, pair_secret=None):
        s = self.raw_client(recv.port)
        chal = ncast.recv_msg(s)
        nonce_r = bytes.fromhex(chal["nonce"])
        recv_pub = bytes.fromhex(chal["pub"])
        nonce_s = os.urandom(32)
        signed = sign_nonce if sign_nonce is not None else nonce_r
        hello = {"type": "hello", "v": 1, "pub": ident.pub_hex, "name": "raw",
                 "nonce": nonce_s.hex(),
                 "sig": ident.key.sign(ncast._hello_input(signed, recv_pub, ident.pub)).hex()}
        if pair_secret is not None:
            import hmac, hashlib
            hello["pair"] = hmac.new(pair_secret, ncast._pair_input(nonce_r, recv_pub, ident.pub),
                                     hashlib.sha256).hexdigest()
        ncast.send_msg(s, hello)
        return ncast.recv_msg(s)


class WireFormatTests(Base):
    def pair(self):
        return socket.socketpair()

    def test_roundtrip(self):
        a, b = self.pair()
        self.addCleanup(a.close); self.addCleanup(b.close)
        ncast.send_msg(a, {"type": "ping", "n": 1})
        self.assertEqual(ncast.recv_msg(b), {"type": "ping", "n": 1})

    def test_media_frames_pass_through_recv_frame(self):
        a, b = self.pair()
        self.addCleanup(a.close); self.addCleanup(b.close)
        ncast.send_frame(a, ncast.T_MEDIA, b"\x47" * 100)
        ftype, payload = ncast.recv_frame(b)
        self.assertEqual((ftype, len(payload)), (ncast.T_MEDIA, 100))

    def test_oversize_control_rejected_on_send(self):
        a, b = self.pair()
        self.addCleanup(a.close); self.addCleanup(b.close)
        with self.assertRaises(ncast.ProtocolError):
            ncast.send_frame(a, ncast.T_CONTROL, b"x" * (ncast.CONTROL_MAX + 1))

    def test_media_type_refused_before_auth_reads(self):
        # recv_msg must refuse a media frame without reading its payload.
        a, b = self.pair()
        self.addCleanup(a.close); self.addCleanup(b.close)
        a.sendall(struct.pack("!BI", ncast.T_MEDIA, 4) + b"abcd")
        with self.assertRaises(ncast.ProtocolError):
            ncast.recv_msg(b)

    def test_unknown_frame_type_and_bad_length(self):
        a, b = self.pair()
        self.addCleanup(a.close); self.addCleanup(b.close)
        a.sendall(struct.pack("!BI", 9, 0))
        with self.assertRaises(ncast.ProtocolError):
            ncast.recv_frame(b)
        a2, b2 = self.pair()
        self.addCleanup(a2.close); self.addCleanup(b2.close)
        a2.sendall(struct.pack("!BI", ncast.T_CONTROL, ncast.CONTROL_MAX + 1))
        with self.assertRaises(ncast.ProtocolError):
            ncast.recv_frame(b2)

    def test_invalid_json_and_missing_type(self):
        for body in (b"{not json", b"[1,2]", b'{"no":"type"}'):
            a, b = self.pair()
            self.addCleanup(a.close); self.addCleanup(b.close)
            ncast.send_frame(a, ncast.T_CONTROL, body)
            with self.assertRaises(ncast.ProtocolError):
                ncast.recv_msg(b)

    def test_truncated_stream_raises_eof(self):
        a, b = self.pair()
        self.addCleanup(b.close)
        a.sendall(struct.pack("!BI", ncast.T_CONTROL, 50) + b"short")
        a.close()
        with self.assertRaises(EOFError):
            ncast.recv_msg(b)

    def test_token_parse_roundtrip_and_rejects_garbage(self):
        recv = self.receiver()
        url = recv.enable_pairing("127.0.0.1")
        host, port, fp, secret = ncast.parse_token(url)
        self.assertEqual((host, port), ("127.0.0.1", recv.port))
        self.assertEqual(len(secret), 32)
        self.assertEqual(fp, recv.identity.tls_fingerprint())
        for bad in ("https://x", "ncast://pair?v=9&fp=00&s=AA&h=a:1", "ncast://pair?v=1&fp=abc&s=AA&h=a:1"):
            with self.assertRaises(ValueError):
                ncast.parse_token(bad)


class AuthTests(Base):
    def test_pairing_requires_pin_before_connection(self):
        from unittest.mock import patch
        with patch.object(ncast.socket, 'create_connection') as connect:
            with self.assertRaises(ncast.AuthError):
                ncast.cast(self.sender(), host="127.0.0.1", port=1,
                           source="test", pair_secret=os.urandom(32), log=_quiet)
            connect.assert_not_called()

    def test_challenge_identity_must_match_tls_key(self):
        recv = self.receiver()
        original = recv.identity
        # Keep the original TLS context but advertise a different application key.
        recv.identity = self.sender()
        with self.assertRaisesRegex(ncast.AuthError, "challenge identity"):
            ncast.cast(self.sender(), host="127.0.0.1", port=recv.port,
                       source="test", pinned_fp=original.tls_fingerprint(),
                       pair_secret=os.urandom(32), log=_quiet)

    def test_tls13_is_negotiated(self):
        recv = self.receiver()
        s = self.raw_client(recv.port)
        self.assertEqual(s.version(), "TLSv1.3")

    def test_wrong_pin_refused_before_any_message(self):
        recv = self.receiver()
        snd = self.sender()
        url = recv.enable_pairing("127.0.0.1")
        _, port, _, secret = ncast.parse_token(url)
        with self.assertRaises(ncast.AuthError) as ctx:
            ncast.cast(snd, host="127.0.0.1", port=port, source="test", pinned_fp="0" * 64,
                       pair_secret=secret, log=_quiet)
        self.assertIn("pinned fingerprint", str(ctx.exception))

    def test_pairing_then_reconnect_without_token(self):
        if not HAS_FFMPEG:
            self.skipTest("ffmpeg not installed")
        out = self.root / "pair.ts"
        recv = self.receiver(out=str(out))
        snd = self.sender()
        url = recv.enable_pairing("127.0.0.1")
        host, port, fp, secret = ncast.parse_token(url)
        sent = ncast.cast(snd, host=host, port=port, source="test", width=320, height=240,
                          fps=10, duration=1, pinned_fp=fp, pair_secret=secret, log=_quiet)
        self.assertGreater(sent, 0)
        # Receiver trusts the sender's key; sender trusts the receiver's key + TLS pin.
        self.assertIn(snd.pub_hex, recv.identity.peers)
        self.assertIn(recv.identity.pub_hex, snd.peers)
        rec = snd.peers[recv.identity.pub_hex]
        self.assertEqual(rec["tls_fp"], fp)

        # Reconnect with no token, using the stored record only.
        sent2 = ncast.cast(snd, host=rec["host"], port=rec["port"], source="test", width=320,
                           height=240, fps=10, duration=1, pinned_fp=rec["tls_fp"],
                           expect_pub=bytes.fromhex(recv.identity.pub_hex), log=_quiet)
        self.assertGreater(sent2, 0)

    def test_reconnect_without_record_is_refused_locally(self):
        recv = self.receiver()
        snd = self.sender()
        with self.assertRaises(ncast.AuthError) as ctx:
            ncast.cast(snd, host="127.0.0.1", port=recv.port, source="test",
                       pinned_fp=recv.identity.tls_fingerprint(), log=_quiet)
        self.assertIn("not paired", str(ctx.exception))

    def test_pairing_token_is_single_use(self):
        if not HAS_FFMPEG:
            self.skipTest("ffmpeg not installed")
        recv = self.receiver()
        url = recv.enable_pairing("127.0.0.1")
        host, port, fp, secret = ncast.parse_token(url)
        ncast.cast(self.sender(), host=host, port=port, source="test", width=160, height=120,
                   fps=5, duration=0.5, pinned_fp=fp, pair_secret=secret, log=_quiet)
        with self.assertRaises(ncast.AuthError) as ctx:
            ncast.cast(self.sender(), host=host, port=port, source="test", pinned_fp=fp,
                       pair_secret=secret, log=_quiet)
        self.assertIn("pairing-closed", str(ctx.exception))

    def test_wrong_token_and_lockout_after_max_attempts(self):
        recv = self.receiver()
        url = recv.enable_pairing("127.0.0.1")
        host, port, fp, _ = ncast.parse_token(url)
        wrong = bytes(32)
        for _ in range(ncast.PAIR_MAX_ATTEMPTS):
            with self.assertRaises(ncast.AuthError) as ctx:
                ncast.cast(self.sender(), host=host, port=port, source="test", pinned_fp=fp,
                           pair_secret=wrong, log=_quiet)
            self.assertIn("bad-pairing-token", str(ctx.exception))
        # Even the correct token is now refused: the window is closed.
        _, _, _, real = ncast.parse_token(url)
        with self.assertRaises(ncast.AuthError) as ctx:
            ncast.cast(self.sender(), host=host, port=port, source="test", pinned_fp=fp,
                       pair_secret=real, log=_quiet)
        self.assertIn("pairing-closed", str(ctx.exception))

    def test_unpaired_sender_is_refused_untrusted(self):
        recv = self.receiver()
        intruder = self.sender()
        reply = self.raw_hello(recv, intruder)
        self.assertEqual(reply, {"type": "error", "reason": "untrusted"})

    def test_replayed_hello_with_stale_nonce_is_refused(self):
        recv = self.receiver()
        snd = self.sender()
        stale = os.urandom(32)  # signature over a nonce the receiver never issued now
        reply = self.raw_hello(recv, snd, sign_nonce=stale)
        self.assertEqual(reply, {"type": "error", "reason": "bad-signature"})

    def test_pairing_proof_cannot_be_replayed_on_new_connection(self):
        recv = self.receiver()
        url = recv.enable_pairing("127.0.0.1")
        _, _, fp, secret = ncast.parse_token(url)
        snd = self.sender()
        # Valid pairing proof bound to a DIFFERENT (stale) receiver nonce must fail.
        reply = self.raw_hello(recv, snd, sign_nonce=os.urandom(32), pair_secret=secret)
        self.assertEqual(reply, {"type": "error", "reason": "bad-signature"})
        self.assertNotIn(snd.pub_hex, recv.identity.peers)

    def test_receiver_consent_is_required(self):
        if not HAS_FFMPEG:
            self.skipTest("ffmpeg not installed")
        recv = self.receiver(accept=lambda info: False)
        url = recv.enable_pairing("127.0.0.1")
        host, port, fp, secret = ncast.parse_token(url)
        with self.assertRaises(ncast.NcastError) as ctx:
            ncast.cast(self.sender(), host=host, port=port, source="test", pinned_fp=fp,
                       pair_secret=secret, log=_quiet)
        self.assertIn("declined", str(ctx.exception))


@unittest.skipUnless(HAS_FFMPEG, "ffmpeg not installed")
class MediaTests(Base):
    def test_h264_stream_decodes_with_expected_frame_count(self):
        out = self.root / "media.ts"
        recv = self.receiver(out=str(out))
        url = recv.enable_pairing("127.0.0.1")
        host, port, fp, secret = ncast.parse_token(url)
        ncast.cast(self.sender(), host=host, port=port, source="test", width=320, height=240,
                   fps=25, duration=2, pinned_fp=fp, pair_secret=secret, log=_quiet)
        probe = subprocess.run(
            ["ffprobe", "-v", "error", "-select_streams", "v:0", "-count_frames",
             "-show_entries", "stream=codec_name,width,height,nb_read_frames",
             "-of", "json", str(out)], capture_output=True, text=True, check=True)
        stream = json.loads(probe.stdout)["streams"][0]
        self.assertEqual(stream["codec_name"], "h264")
        self.assertEqual((int(stream["width"]), int(stream["height"])), (320, 240))
        self.assertGreaterEqual(int(stream["nb_read_frames"]), 40)  # ~50 expected at 25 fps x 2 s

    def test_encoder_failure_is_reported(self):
        recv = self.receiver()
        url = recv.enable_pairing("127.0.0.1")
        host, port, fp, secret = ncast.parse_token(url)
        with self.assertRaises(ncast.NcastError) as ctx:
            ncast.cast(self.sender(), host=host, port=port, source="file:/nonexistent.mp4",
                       width=320, height=240, fps=10, pinned_fp=fp, pair_secret=secret, log=_quiet)
        self.assertIn("encoder failed", str(ctx.exception))


if __name__ == "__main__":
    unittest.main(verbosity=2)
