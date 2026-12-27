import math, unittest
from came_union import build

def ring(r, n=96, cx=0, cy=0):
 return [(cx+r*math.cos(2*math.pi*i/n),cy+r*math.sin(2*math.pi*i/n)) for i in range(n)]+[(cx+r,cy)]
def curved():
 paths=[ring(1),ring(.2)]
 for k in range(8):
  q=[]
  for i in range(33):
   r=.2+.8*i/32;theta=2*math.pi*k/8+.18*math.sin(math.pi*(r-.2)/.8);q.append((r*math.cos(theta),r*math.sin(theta)))
  paths.append(q)
 return paths

def panel_centerlines():
 # Same original medallion paths as the independent optical witness; no Blender or runtime.
 def rad(k,a):
  if k==1:return .034+.0014*math.sin(10*a+.3)
  if k==2:return .080+.006*math.sin(10*a+.3)
  if k==3:return .119+.009*math.sin(10*a+.3)
  if k==4:return .145+.0018*math.sin(5*a+.6)
  if k==5:return .158
  raise ValueError(k)
 twist=[0.,-.21,-.075,.14,.23,.23]
 def xy(k,t,a):
  r=(1-t)*rad(k,a)+t*rad(k+1,a);ang=a+(1-t)*twist[k]+t*twist[k+1];return r*math.cos(ang),.185+r*math.sin(ang)
 paths=[]
 for k in range(1,6):
  pts=[(rad(k,a)*math.cos(a+twist[k]),.185+rad(k,a)*math.sin(a+twist[k])) for i in range(240) for a in (2*math.pi*i/240,)];paths.append(pts+[pts[0]])
 for k,count in [(1,10),(2,10),(3,20),(4,20)]:
  for j in range(count):paths.append([xy(k,i/35,2*math.pi*j/count) for i in range(36)])
 return paths

class CameTests(unittest.TestCase):
 def test_ring_cross(self):
  m=build([[(0,0),(1,0),(1,1),(0,1),(0,0)],[(.5,0),(.5,1)],[(0,.5),(1,.5)]],.12,.05,.04,.007)[2]
  self.assertEqual((m['vertices'],m['triangles'],m['euler'],m['genus_total']),(448,908,-6,4));self.assertLess(abs(m['volume_error']),1e-12)
 def test_curved(self):
  m=build(curved(),.06,.025,.03,.006)[2];self.assertEqual((m['components'],m['genus_total']),(1,9));self.assertLess(abs(m['volume_error']),1e-12)
 def test_disconnected(self):
  m=build([ring(.5,48),ring(.5,48,cx=2)],.08,.04,.03,.006)[2];self.assertEqual((m['components'],m['genus_total']),(2,2));self.assertLess(abs(m['volume_error']),1e-12)
 def test_invalid(self):
  for lines in ([[(0,0),(0,0)]],[[(0,0),(float('nan'),0)]],[]):
   with self.assertRaises(ValueError):build(lines,.12,.05,.04,.007)
  with self.assertRaises(ValueError):build([[(0,0),(1,0)]],.01,.02,.04,.007)
 def test_panel_paths(self):
  m=build(panel_centerlines(),.0061,.0017,.0063,.00105)[2];self.assertEqual(m['components'],1);self.assertLess(abs(m['volume_error']),1e-12)
if __name__=='__main__':unittest.main()
