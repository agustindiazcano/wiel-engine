import math,unittest
from resample import dp,simplify_panel
from test_came_union import panel_centerlines,curved
from came_union import build

class ResampleTests(unittest.TestCase):
 def test_polyline_anchors(self):
  p=[(0.,0.),(.5,.01),(1.,0.),(1.5,.01),(2.,0.)]
  q,e=dp(p,.02,[0,2,4]);self.assertEqual(q,[p[0],p[2],p[4]]);self.assertAlmostEqual(e,.01)
 def test_continuous_curve_sample_bound(self):
  p=[(math.cos(i*math.pi/128),math.sin(i*math.pi/128)) for i in range(129)]
  q,e=dp(p,.003,[0,64,128]);self.assertLessEqual(e,.003);self.assertIn(p[64],q);self.assertLess(len(q),len(p))
 def test_invalid(self):
  p=[(0.,0.),(1.,0.)]
  for eps,locks in [(float('nan'),[0,1]),(0,[0,1]),(.1,[1,0]),(.1,[0,0,1]),(.1,[0]),(.1,[0,.5,1])]:
   with self.assertRaises(ValueError):dp(p,eps,locks)
 def test_actual_panel(self):
  p=panel_centerlines();q,e=simplify_panel(p);self.assertEqual(len(q),65);self.assertLessEqual(e,5e-5);self.assertEqual(sum(map(len,q)),1330)
  for i,x in enumerate(p):
   locked=x[::24 if i<2 else 12] if i<5 else [x[0],x[-1]];self.assertTrue(all(v in q[i] for v in locked))
  v,f,m=build(q,.0061,.0017,.0063,.00105,5e-6,4);self.assertEqual((m['triangles'],m['genus_total']),(56848,61));self.assertLess(abs(m['volume_error']),1e-12)
 def test_heldout_curved_network(self):
  p=curved();q=[dp(x,.0005,list(range(0,len(x),12)) if i<2 else [0,len(x)-1])[0] for i,x in enumerate(p)]
  m=build(q,.06,.025,.03,.006)[2];self.assertEqual(m['components'],1);self.assertEqual(m['genus_total'],9);self.assertLess(m['triangles'],20832)
if __name__=='__main__':unittest.main()
