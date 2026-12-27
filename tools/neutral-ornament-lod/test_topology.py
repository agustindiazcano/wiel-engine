import unittest,numpy as np
from topology_controls import strict_cancel,audit_welded
P=np.array([[0,0,0],[1,0,0],[0,1,0],[0,0,1]],float)
I=np.array([0,2,1,0,1,3,1,2,3,2,0,3],np.int32)
class TestTopology(unittest.TestCase):
 def test_closed(self):
  r=audit_welded(P,I);self.assertEqual(r['boundary_edges'],0);self.assertEqual(r['nonmanifold_edges'],0);self.assertEqual(r['bad_source_vertices'],[])
 def test_opposite_cancellation(self):
  # Additional opposite-oriented isolated source triangle pair (not a source tetra face).
  a=np.r_[I,[4,5,6,4,6,5]].astype(np.int64);v=np.vstack([P,[[2,0,0],[2,1,0],[2,0,1]]])
  self.assertGreater(audit_welded(v,a)['duplicate_faces'],0)
  out,removed=strict_cancel(a);self.assertTrue(np.array_equal(out,I));self.assertEqual(len(removed),1)
  self.assertEqual(audit_welded(v,out)['bad_source_vertices'],[])
 def test_fail_closed_same_winding(self):
  with self.assertRaises(ValueError):strict_cancel(np.r_[I,[4,5,6,5,6,4]])
 def test_fail_closed_triple(self):
  with self.assertRaises(ValueError):strict_cancel(np.r_[I,[4,5,6,4,6,5,5,4,6]])
 def test_fail_invalid(self):
  for bad in (np.array([0,1]),np.array([-1,0,1]),np.array([0.,1.,2.])):
   with self.assertRaises(ValueError):audit_welded(P,bad)
 def test_boundary_detect(self):
  r=audit_welded(P,I[:-3]);self.assertEqual(r['boundary_edges'],3);self.assertTrue(r['bad_source_vertices'])
if __name__=='__main__':unittest.main()
