"""Independent Python oracle for the draft Ncast control envelope, not a transport."""
from dataclasses import dataclass
import struct

HEADER = struct.Struct('!4sBBHHHIQ')
MAX_PAYLOAD = 65536
PING, PONG, CRITICAL = 2, 3, 1

class ProtocolError(ValueError):
    pass

class Scanner:
    def __init__(self, data):
        self.data, self.pos, self.budget = data, 0, 4096
    def take(self, n):
        if n > len(self.data)-self.pos:
            raise ProtocolError('truncated CBOR')
        old = self.pos
        self.pos += n
        return self.data[old:self.pos]
    def head(self):
        self.budget -= 1
        if self.budget < 0:
            raise ProtocolError('CBOR item limit')
        b = self.take(1)[0]
        a = b & 31
        if a < 24:
            return b >> 5, a
        if a > 27:
            raise ProtocolError('indefinite or reserved CBOR')
        n = int.from_bytes(self.take(1 << (a-24)), 'big')
        if n < (24,256,65536,4294967296)[a-24]:
            raise ProtocolError('nonminimal CBOR')
        return b >> 5, n
    def item(self, depth=0):
        if depth > 16:
            raise ProtocolError('CBOR depth')
        m,n = self.head()
        if m == 0: return n
        if m in (2,3):
            b = self.take(n)
            if m == 2: return b
            try: return b.decode('utf-8')
            except UnicodeError as e: raise ProtocolError('invalid UTF-8') from e
        if m == 4:
            if n > self.budget: raise ProtocolError('array limit')
            return [self.item(depth+1) for _ in range(n)]
        if m == 5:
            if n > self.budget//2: raise ProtocolError('map limit')
            out, prev = {}, -1
            for _ in range(n):
                k,v = self.head()
                if k != 0 or v <= prev: raise ProtocolError('invalid map key/order')
                out[v] = self.item(depth+1)
                prev = v
            return out
        if m == 7 and n in (20,21,22): return {20:False,21:True,22:None}[n]
        raise ProtocolError('unsupported CBOR type')

def payload_decode(data):
    if not data or len(data)>MAX_PAYLOAD or data[0]>>5 != 5:
        raise ProtocolError('expected bounded CBOR map')
    s = Scanner(data)
    value = s.item()
    if s.pos != len(data): raise ProtocolError('trailing CBOR')
    return value

@dataclass(frozen=True)
class Frame:
    kind: int
    flags: int
    id: int
    payload: bytes
    @property
    def known(self): return self.kind in (PING,PONG)
    @classmethod
    def decode(cls,data):
        if len(data)<HEADER.size: raise ProtocolError('short header')
        magic,major,minor,kind,flags,reserved,n,id = HEADER.unpack_from(data)
        if magic != b'NCST' or (major,minor)!=(1,0): raise ProtocolError('magic/version')
        if flags & ~CRITICAL or reserved or not id: raise ProtocolError('flags/reserved/id')
        if n>MAX_PAYLOAD or len(data)!=HEADER.size+n: raise ProtocolError('length')
        payload = bytes(data[HEADER.size:])
        body = payload_decode(payload)
        f = cls(kind,flags,id,payload)
        if f.known:
            if set(body)!={0} or type(body[0]) is not int: raise ProtocolError('probe schema')
        elif flags & CRITICAL: raise ProtocolError('unknown critical message')
        return f
    def encode(self):
        if len(self.payload)>MAX_PAYLOAD: raise ProtocolError('length')
        try: data=HEADER.pack(b'NCST',1,0,self.kind,self.flags,0,len(self.payload),self.id)+self.payload
        except struct.error as e: raise ProtocolError('header range') from e
        self.decode(data)
        return data

# Independent policy model: events here are trusted local assertions, never wire commands.
_TRANSITIONS = {
    ('Idle','Discover'):'Discovering', ('Discovering','BeginPairing'):'Pairing',
    ('Discovering','BeginTrusted'):'Authenticating', ('Pairing','PairVerified'):'Authenticating',
    ('Authenticating','AuthVerified'):'Negotiating', ('Negotiating','Consented'):'Connecting',
    ('Connecting','TransportReady'):'Streaming', ('Streaming','PrivacyPause'):'Paused',
    ('Paused','LocalResume'):'Streaming', ('Reconnecting','ReauthAndConsent'):'Connecting',
    ('Stopping','Closed'):'Closed', ('Error','Closed'):'Closed',
    **{(s,'LinkLost'):'Reconnecting' for s in ('Streaming','Paused','Connecting')},
}
class Session:
    def __init__(self): self._state='Idle'
    @property
    def state(self): return self._state
    @property
    def media_allowed(self): return self._state=='Streaming'
    def apply(self,event):
        nxt=_TRANSITIONS.get((self._state,event))
        if nxt is None and self._state not in ('Closed','Stopping','Error'):
            nxt={'Stop':'Stopping','Fail':'Error'}.get(event)
        if nxt is None: raise ProtocolError('illegal transition')
        self._state=nxt
        return nxt
