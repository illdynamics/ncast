import json, random, struct, unittest
from pathlib import Path
from conformance.control import Frame, ProtocolError, payload_decode
GOLDEN=bytes.fromhex('4e4353540100000200000000000000030000000000000001a10001')
class ControlTests(unittest.TestCase):
    def test_golden(self):
        self.assertEqual(Frame.decode(GOLDEN), Frame(2,0,1,b'\xa1\x00\x01'))
        self.assertEqual(Frame.decode(GOLDEN).encode(),GOLDEN)
    def test_vectors(self):
        vectors=json.loads((Path(__file__).parents[1]/'conformance/vectors.json').read_text())
        for v in vectors:
            with self.subTest(v=v['name']):
                if v['valid']: self.assertEqual(Frame.decode(bytes.fromhex(v['hex'])).encode().hex(),v['hex'])
                else:
                    with self.assertRaises(ProtocolError): Frame.decode(bytes.fromhex(v['hex']))
    def test_every_truncation(self):
        for i in range(len(GOLDEN)):
            with self.assertRaises(ProtocolError): Frame.decode(GOLDEN[:i])
    def test_probe_schema(self):
        for b in (b'\xa0',b'\xa1\x00\xf5',b'\xa1\x01\x01',b'\xa2\x00\x01\x01\x01'):
            with self.assertRaises(ProtocolError): Frame(2,0,1,b).encode()
    def test_cbor_bounds(self):
        for b in (b'\xa1\x00'+b'\x81'*18+b'\x00', b'\xa1\x00\x99\x10\x00'+b'\x00'*4096, b'\xa1\x00\x5b'+b'\xff'*8):
            with self.assertRaises(ProtocolError): payload_decode(b)
    def test_deterministic_mutation(self):
        rng=random.Random(67)
        for _ in range(5000):
            b=bytearray(GOLDEN)
            for _ in range(rng.randint(1,5)): b[rng.randrange(len(b))]=rng.randrange(256)
            try: f=Frame.decode(b)
            except ProtocolError: continue
            self.assertEqual(f.encode(),bytes(b))
if __name__=='__main__': unittest.main()
