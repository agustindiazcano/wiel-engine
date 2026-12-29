import struct,tempfile,unittest
from pathlib import Path
from pack_lut import pack
class Packing(unittest.TestCase):
 def test_aligned_payload_and_error(self):
  with tempfile.TemporaryDirectory()as tmp:
   p=Path(tmp)/'grid.pfm';p.write_bytes(b'PF\n32 24\n-1.0\n'+struct.pack('<fff',.123456,.5,.98)*32*24)
   data,m=pack(p);self.assertEqual(len(data),6144);self.assertEqual(m['aligned_bytes_per_row'],256);self.assertLess(m['max_abs_half_quantization'],.00025);self.assertEqual(struct.unpack('<eeee',data[:8])[-1],1.)
 def test_padding_and_bad_bytes(self):
  with tempfile.TemporaryDirectory()as tmp:
   p=Path(tmp)/'grid.pfm';p.write_bytes(b'PF\n3 2\n-1.0\n'+struct.pack('<fff',.1,.2,.3)*6);data,m=pack(p);self.assertEqual(len(data),512);self.assertEqual(data[24:256],bytes(232));p.write_bytes(b'PF\n3 2\n-1.0\n');self.assertRaises(ValueError,pack,p)
 def test_reject_nan(self):
  with tempfile.TemporaryDirectory()as tmp:
   p=Path(tmp)/'grid.pfm';p.write_bytes(b'PF\n2 2\n-1.0\n'+struct.pack('<fff',float('nan'),0.,0.)*4);self.assertRaises(ValueError,pack,p)
if __name__=='__main__':unittest.main()
