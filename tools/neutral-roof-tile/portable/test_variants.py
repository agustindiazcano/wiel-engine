import random,unittest
from collections import Counter
from balance_variants import solve_graph
class TestGraphLayout(unittest.TestCase):
    def test_heldout(self):
        for seed in (13,1996,147):
            rng=random.Random(seed);n=60
            c=[rng.randrange(5) for _ in range(n)];g=[str(i%2) for i in range(n)]
            edges=[(i,j,3 if (i-j)==1 else 1) for i in range(n) for j in range(max(0,i-3),i)]
            def score(x):return sum(w for a,b,w in edges if x[a]==x[b])
            x=solve_graph(c,g,edges,steps=6000,seed=seed)
            self.assertEqual(x,solve_graph(c,g,edges,steps=6000,seed=seed))
            self.assertEqual(Counter(zip(g,x)),Counter(zip(g,c)))
            self.assertLess(score(x),score(c)*.35)
    def test_generator(self):
        c=[0,0,1,1];g=["a"]*4;edges=[(0,1,2),(1,2,1),(2,3,2)]
        self.assertEqual(solve_graph(c,g,edges,steps=100),solve_graph(c,g,iter(edges),steps=100))
    def test_small(self):
        self.assertEqual(solve_graph([3,2],['a','b'],[(0,1,1)]),[3,2])
        self.assertEqual(solve_graph([0,0],['a','a'],[(0,1,1)],steps=10),[0,0])
    def test_invalid(self):
        for edges in [[(0,0,1)],[(0,2,1)],[(0,1,0)],[(0,1,float('nan'))],[(0,1,True)],[(0,1,'bad')],[(0,1,1),(1,0,1)]]:
            with self.assertRaises(ValueError):solve_graph([0,1],['a','a'],edges)
        with self.assertRaises(ValueError):solve_graph([1],[],[])
if __name__=='__main__':unittest.main()
