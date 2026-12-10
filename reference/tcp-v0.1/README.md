# Ncast TCP experimental reference

**Local test reference only.** Not the Ncast WebRTC wire profile. Do not expose to untrusted networks; this is not independently audited. Two hardening checks were added after import: first pairing requires an out-of-band pin, and the challenge key must equal the TLS key.

Minimal, tested, Python implementation of the Ncast v0.1 casting protocol.

- `ncast.py`: the whole implementation (~630 lines, stdlib + `cryptography` + `ffmpeg`).
- `NCAST-SPEC-v0.1.md`: normative protocol description.
- `STATUS-AND-RESEARCH.md`: what was verified, what was not, research answers, risks.
- `tests/test_ncast.py`: 20 tests.

## Install

    python3 -m pip install cryptography
    # plus an ffmpeg binary with libx264 on PATH

## Quick start (two terminals, same machine or two machines)

Receiver (shows a pairing token, asks for consent per session):

    python3 ncast.py --home ~/.ncast-rx receive --bind 192.168.1.20 --port 47878 --pair \
        --advertise 192.168.1.20 --out ~/Videos/cast.ts

Sender (first connection uses the token; the token is single use):

    python3 ncast.py --home ~/.ncast-tx send --token 'ncast://pair?...' --source test

Later connections need no token:

    python3 ncast.py --home ~/.ncast-tx send --peer <first 16 hex chars of receiver key> --source file:movie.mp4

Sources: `test` (generated pattern), `file:PATH`, `x11` (X11 screen capture, untested here).

## Tests

    python3 -m unittest discover -s tests -v

`--accept-all` skips consent. Use it only for tests and demos.
