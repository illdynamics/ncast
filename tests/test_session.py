import unittest
from conformance.control import Session, ProtocolError
class SessionTests(unittest.TestCase):
    def start(self,s,paired):
        for e in ['Discover']+(['BeginPairing','PairVerified'] if not paired else ['BeginTrusted'])+['AuthVerified','Consented']:
            s.apply(e);self.assertFalse(s.media_allowed)
        s.apply('TransportReady');self.assertTrue(s.media_allowed)
    def test_pair_and_consent(self):
        s=Session();self.start(s,False)
        s.apply('PrivacyPause');self.assertFalse(s.media_allowed)
        s.apply('LocalResume');self.assertTrue(s.media_allowed)
    def test_reconnect_requires_fresh_consent(self):
        s=Session();self.start(s,True);s.apply('LinkLost')
        self.assertFalse(s.media_allowed)
        with self.assertRaises(ProtocolError):s.apply('TransportReady')
        s.apply('ReauthAndConsent');self.assertFalse(s.media_allowed)
        s.apply('TransportReady');self.assertTrue(s.media_allowed)
    def test_illegal_and_terminal(self):
        s=Session()
        for e in ['AuthVerified','Consented','TransportReady','LocalResume']:
            with self.assertRaises(ProtocolError):s.apply(e)
        s.apply('Fail');self.assertFalse(s.media_allowed);s.apply('Closed')
        with self.assertRaises(ProtocolError):s.apply('Discover')
