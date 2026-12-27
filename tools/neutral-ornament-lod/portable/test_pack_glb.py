import json, tempfile, unittest
from pathlib import Path
from pack_glb import pack

class PackTests(unittest.TestCase):
    def setUp(self):
        self.t=tempfile.TemporaryDirectory(); self.root=Path(self.t.name)
        self.src=self.root/'fixture.gltf'; self.out=self.root/'result.glb'
        (self.root/'mesh.bin').write_bytes(b'abc')
        (self.root/'pic.jpg').write_bytes(b'\xff\xd8fixture')
        self.j={'asset':{'version':'2.0'}, 'buffers':[{'byteLength':3,'uri':'mesh.bin'}], 'bufferViews':[{'buffer':0,'byteLength':3}], 'images':[{'mimeType':'image/jpeg','uri':'pic.jpg'}]}
    def tearDown(self): self.t.cleanup()
    def write(self): self.src.write_text(json.dumps(self.j))
    def test_exact_and_deterministic(self):
        self.write(); a=pack(self.src,self.out); raw=self.out.read_bytes(); b=pack(self.src,self.out)
        self.assertEqual(a,b); self.assertEqual(raw,self.out.read_bytes()); self.assertTrue(a['exact_roundtrip'])
    def test_invalid_view(self):
        self.j['bufferViews'][0]['byteLength']=4; self.write()
        with self.assertRaisesRegex(ValueError,'out of bounds'): pack(self.src,self.out)
    def test_bad_mime(self):
        self.j['images'][0]['mimeType']='image/png'; self.write()
        with self.assertRaisesRegex(ValueError,'bad PNG'): pack(self.src,self.out)
    def test_path_escape(self):
        self.j['buffers'][0]['uri']='../mesh.bin'; self.write()
        with self.assertRaisesRegex(ValueError,'outside'): pack(self.src,self.out)
    def test_remote(self):
        self.j['images'][0]['uri']='https://example.org/image.jpg'; self.write()
        with self.assertRaisesRegex(ValueError,'relative'): pack(self.src,self.out)
    def test_extensions(self):
        self.j['extensionsUsed']=['X']; self.write()
        with self.assertRaisesRegex(ValueError,'unextended'): pack(self.src,self.out)
if __name__=='__main__': unittest.main()
