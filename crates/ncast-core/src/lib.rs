//! Experimental Ncast WebRTC control foundation. No network or authentication here.
//! Only call authenticated/consent events after independent verification.
#![forbid(unsafe_code)]
pub const HEADER: usize = 24;
pub const MAX_PAYLOAD: usize = 65536;
pub const CRITICAL: u16 = 1;
pub const PING: u16 = 2;
pub const PONG: u16 = 3;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Length,
    Magic,
    Version,
    Flags,
    Reserved,
    Id,
    Cbor,
    Critical,
    Transition,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub kind: u16,
    pub flags: u16,
    pub id: u64,
    pub payload: &'a [u8],
}
impl<'a> Frame<'a> {
    pub fn decode(data: &'a [u8]) -> Result<Self, Error> {
        if data.len() < HEADER {
            return Err(Error::Length);
        }
        if &data[..4] != b"NCST" {
            return Err(Error::Magic);
        }
        if data[4..6] != [1, 0] {
            return Err(Error::Version);
        }
        let kind = u16::from_be_bytes([data[6], data[7]]);
        let flags = u16::from_be_bytes([data[8], data[9]]);
        if flags & !CRITICAL != 0 {
            return Err(Error::Flags);
        }
        if data[10..12] != [0, 0] {
            return Err(Error::Reserved);
        }
        let n = u32::from_be_bytes(data[12..16].try_into().unwrap()) as usize;
        let id = u64::from_be_bytes(data[16..24].try_into().unwrap());
        if n > MAX_PAYLOAD || data.len() - HEADER != n {
            return Err(Error::Length);
        }
        if id == 0 {
            return Err(Error::Id);
        }
        let payload = &data[HEADER..];
        validate_payload(payload)?;
        if matches!(kind, PING | PONG) {
            validate_probe(payload)?;
        } else if flags & CRITICAL != 0 {
            return Err(Error::Critical);
        }
        Ok(Self {
            kind,
            flags,
            id,
            payload,
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        if self.payload.len() > MAX_PAYLOAD {
            return Err(Error::Length);
        }
        let mut out = Vec::with_capacity(HEADER + self.payload.len());
        out.extend_from_slice(b"NCST\x01\x00");
        out.extend_from_slice(&self.kind.to_be_bytes());
        out.extend_from_slice(&self.flags.to_be_bytes());
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&(self.payload.len() as u32).to_be_bytes());
        out.extend_from_slice(&self.id.to_be_bytes());
        out.extend_from_slice(self.payload);
        Frame::decode(&out)?;
        Ok(out)
    }
    pub fn is_known(&self) -> bool {
        matches!(self.kind, PING | PONG)
    }
}
// Deliberately restricted deterministic CBOR: definite lengths, uint map keys in
// ascending numeric order, shortest integers/lengths, no tags, floats or negatives.
struct Scanner<'a> {
    bytes: &'a [u8],
    pos: usize,
    budget: usize,
}
impl<'a> Scanner<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        let end = self.pos.checked_add(n).ok_or(Error::Cbor)?;
        let out = self.bytes.get(self.pos..end).ok_or(Error::Cbor)?;
        self.pos = end;
        Ok(out)
    }
    fn head(&mut self) -> Result<(u8, u64), Error> {
        if self.budget == 0 {
            return Err(Error::Cbor);
        }
        self.budget -= 1;
        let b = self.take(1)?[0];
        let a = b & 31;
        let n = match a {
            0..=23 => a as u64,
            24..=27 => {
                let len = 1usize << (a - 24);
                let mut v = 0u64;
                for b in self.take(len)? {
                    v = (v << 8) | (*b as u64);
                }
                let min = match len {
                    1 => 24,
                    2 => 256,
                    4 => 65536,
                    _ => 4294967296,
                };
                if v < min {
                    return Err(Error::Cbor);
                }
                v
            }
            _ => return Err(Error::Cbor),
        };
        Ok((b >> 5, n))
    }
    fn item(&mut self, depth: usize) -> Result<(), Error> {
        if depth > 16 {
            return Err(Error::Cbor);
        }
        let (m, n) = self.head()?;
        match m {
            0 => Ok(()),
            2 | 3 => {
                let s = self.take(usize::try_from(n).map_err(|_| Error::Cbor)?)?;
                if m == 3 {
                    std::str::from_utf8(s).map_err(|_| Error::Cbor)?;
                }
                Ok(())
            }
            4 => {
                if n > self.budget as u64 {
                    return Err(Error::Cbor);
                }
                for _ in 0..n {
                    self.item(depth + 1)?;
                }
                Ok(())
            }
            5 => {
                if n > self.budget as u64 / 2 {
                    return Err(Error::Cbor);
                }
                let mut prev = None;
                for _ in 0..n {
                    let (k, v) = self.head()?;
                    if k != 0 || prev.is_some_and(|p| v <= p) {
                        return Err(Error::Cbor);
                    }
                    prev = Some(v);
                    self.item(depth + 1)?;
                }
                Ok(())
            }
            7 if matches!(n, 20..=22) => Ok(()),
            _ => Err(Error::Cbor),
        }
    }
}
pub fn validate_payload(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() > MAX_PAYLOAD || bytes.first().map(|b| b >> 5) != Some(5) {
        return Err(Error::Cbor);
    }
    let mut s = Scanner {
        bytes,
        pos: 0,
        budget: 4096,
    };
    s.item(0)?;
    if s.pos != bytes.len() {
        return Err(Error::Cbor);
    }
    Ok(())
}
fn validate_probe(bytes: &[u8]) -> Result<(), Error> {
    // Exactly {0: uint}; no additional fields for the initial conformance probes.
    let mut s = Scanner {
        bytes,
        pos: 0,
        budget: 3,
    };
    if s.head()? != (5, 1) || s.head()? != (0, 0) || s.head()?.0 != 0 || s.pos != bytes.len() {
        return Err(Error::Cbor);
    }
    Ok(())
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Discovering,
    Pairing,
    Authenticating,
    Negotiating,
    Connecting,
    Streaming,
    Paused,
    Reconnecting,
    Stopping,
    Closed,
    Error,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Discover,
    BeginPairing,
    BeginTrusted,
    PairVerified,
    AuthVerified,
    Consented,
    TransportReady,
    PrivacyPause,
    LocalResume,
    LinkLost,
    ReauthAndConsent,
    Stop,
    Closed,
    Fail,
}
#[derive(Debug)]
pub struct Session {
    state: State,
}
impl Default for Session {
    fn default() -> Self {
        Self { state: State::Idle }
    }
}
impl Session {
    pub fn state(&self) -> State {
        self.state
    }
    pub fn media_allowed(&self) -> bool {
        self.state == State::Streaming
    }
    pub fn apply(&mut self, event: Event) -> Result<State, Error> {
        use Event as E;
        use State as S;
        self.state = match (self.state, event) {
            (S::Idle, E::Discover) => S::Discovering,
            (S::Discovering, E::BeginPairing) => S::Pairing,
            (S::Discovering, E::BeginTrusted) | (S::Pairing, E::PairVerified) => S::Authenticating,
            (S::Authenticating, E::AuthVerified) => S::Negotiating,
            (S::Negotiating, E::Consented) => S::Connecting,
            (S::Connecting, E::TransportReady) => S::Streaming,
            (S::Streaming, E::PrivacyPause) => S::Paused,
            (S::Paused, E::LocalResume) => S::Streaming,
            (S::Streaming | S::Paused | S::Connecting, E::LinkLost) => S::Reconnecting,
            (S::Reconnecting, E::ReauthAndConsent) => S::Connecting,
            (S::Stopping | S::Error, E::Closed) => S::Closed,
            (S::Closed | S::Error | S::Stopping, _) => return Err(Error::Transition),
            (_, E::Stop) => S::Stopping,
            (_, E::Fail) => S::Error,
            _ => return Err(Error::Transition),
        };
        Ok(self.state)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const GOLDEN: &[u8]=b"NCST\x01\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x01\xa1\x00\x01";
    #[test]
    fn golden() {
        let f = Frame::decode(GOLDEN).unwrap();
        assert_eq!(f.id, 1);
        assert_eq!(f.encode().unwrap(), GOLDEN);
    }
    #[test]
    fn truncation() {
        for n in 0..GOLDEN.len() {
            assert!(Frame::decode(&GOLDEN[..n]).is_err());
        }
    }
    #[test]
    fn cbor_rejections() {
        for b in [
            &[0xa1, 0, 0x18, 1][..],
            &[0xa2, 0, 1, 0, 2],
            &[0xa1, 0, 0x61, 0xff],
            &[0xbf, 0xff],
            &[0xa0, 0],
            &[0xa1, 0, 0xc0, 0],
        ] {
            assert!(validate_payload(b).is_err());
        }
    }
    #[test]
    fn unknown() {
        let f = Frame {
            kind: 500,
            flags: 0,
            id: 1,
            payload: &[0xa0],
        };
        assert!(!Frame::decode(&f.encode().unwrap()).unwrap().is_known());
        assert_eq!(Frame { flags: 1, ..f }.encode(), Err(Error::Critical));
    }
    #[test]
    fn consent() {
        let mut s = Session::default();
        assert!(s.apply(Event::TransportReady).is_err());
        for e in [
            Event::Discover,
            Event::BeginTrusted,
            Event::AuthVerified,
            Event::Consented,
            Event::TransportReady,
        ] {
            s.apply(e).unwrap();
        }
        assert!(s.media_allowed());
        s.apply(Event::PrivacyPause).unwrap();
        assert!(!s.media_allowed());
        s.apply(Event::LinkLost).unwrap();
        assert!(s.apply(Event::TransportReady).is_err());
        s.apply(Event::ReauthAndConsent).unwrap();
        assert!(!s.media_allowed());
        s.apply(Event::TransportReady).unwrap();
        s.apply(Event::Stop).unwrap();
        assert!(!s.media_allowed());
        s.apply(Event::Closed).unwrap();
        assert!(s.apply(Event::Discover).is_err());
    }
}
