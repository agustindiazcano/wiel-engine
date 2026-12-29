import unittest
from came_union import build
from resample import simplify_panel
from test_came_union import panel_centerlines

class ProfileTests(unittest.TestCase):
 def test_linear_and_crown_on_square(self):
  p=[[(0,0),(1,0),(1,1),(0,1),(0,0)],[(.5,0),(.5,1)],[(0,.5),(1,.5)]];a=build(p,.12,.05,.04,.007)[2]
  for kw in ({'chamfer':.002},{'crown_width':.025,'crown_drop':.004,'crown_bands':3}):
   v,f,b=build(p,.12,.05,.04,.007,**kw)
   self.assertEqual(b['genus_total'],a['genus_total']);self.assertEqual(b['area_flange'],a['area_flange']);self.assertLess(abs(b['volume_error']),1e-12);self.assertLess(b['volume'],a['volume']);self.assertAlmostEqual(b['volume']+b['chamfer_removed_volume'],a['volume'],places=12)
   self.assertAlmostEqual(max(q[2] for q in v),.02);self.assertAlmostEqual(min(q[2] for q in v),-.02)
 def test_invalid_profiles(self):
  p=[[(0,0),(1,0)]]
  for kw in ({'chamfer':.01},{'crown_width':.1,'crown_drop':.004},{'crown_width':.02,'crown_drop':.02},{'crown_width':.02,'crown_drop':.004,'crown_bands':1},{'chamfer':.002,'crown_width':.02,'crown_drop':.004}):
   with self.assertRaises(ValueError):build(p,.12,.05,.04,.007,**kw)
 def test_actual_crown(self):
  p,_=simplify_panel(panel_centerlines());v,f,m=build(p,.0061,.0017,.0063,.00105,5e-6,4,crown_width=.0015,crown_drop=.0006,crown_bands=2)
  self.assertEqual((m['vertices'],m['triangles'],m['genus_total']),(43580,87400,61));self.assertLess(abs(m['volume_error']),1e-12);self.assertGreater(m['chamfer_removed_volume'],0)
 def test_actual_chamfer(self):
  p,_=simplify_panel(panel_centerlines());v,f,m=build(p,.0061,.0017,.0063,.00105,5e-6,4,chamfer=.00035)
  self.assertEqual((m['vertices'],m['triangles'],m['genus_total']),(32180,64600,61));self.assertLess(abs(m['volume_error']),1e-12)
if __name__=='__main__':unittest.main()
