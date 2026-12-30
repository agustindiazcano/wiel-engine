//! Structural support graph: what holds what in a building, and which parts are left without
//! support when others break. The search is implemented both in pure Rust (`hold_rust`) and in
//! `csrc/phys/struct_graph.h`.

/// States of a part: broken, present, and resting on the ground.
pub const GONE: u8 = 0;
pub const THERE: u8 = 1;
pub const ROOTED: u8 = 2;
/// Depth of a part that nothing holds.
pub const NEVER: u8 = 255;

#[derive(Default, Clone, Debug)]
pub struct Struts {
    /// Edges of each part in `to` and `cost`, up to those of the next one.
    first: Vec<u32>,
    to: Vec<u16>,
    /// 0 for what rests on the part and 1 for what hangs from its side.
    cost: Vec<u8>,
    /// How many parts away from something resting on the ground each part can hang.
    pub limit: Vec<u8>,
    /// State of each part in the untouched structure.
    pub feet: Vec<u8>,
}

impl Struts {
    /// `edges` go from what holds to what is held, with their cost (`0` or `1`).
    pub fn new(count: usize, edges: &[(u16, u16, u8)]) -> Self {
        let mut s = Self {
            first: vec![0; count + 1],
            to: vec![0; edges.len()],
            cost: vec![0; edges.len()],
            limit: vec![2; count],
            feet: vec![THERE; count],
        };
        for e in edges {
            s.first[e.0 as usize + 1] += 1;
        }
        for i in 0..count {
            s.first[i + 1] += s.first[i];
        }
        let mut at = s.first.clone();
        for &(from, to, cost) in edges {
            let k = &mut at[from as usize];
            (s.to[*k as usize], s.cost[*k as usize]) = (to, cost);
            *k += 1;
        }
        s
    }

    /// Fills `depth` with how far each part hangs, or `NEVER`, and returns how many are held.
    pub fn hold(&self, feet: &[u8], depth: &mut [u8]) -> usize {
        #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
        return crate::ffi::hold(&self.first, &self.to, &self.cost, &self.limit, feet, depth);
        #[cfg(not(all(feature = "c-kernels", not(target_arch = "wasm32"))))]
        self.hold_rust(feet, depth)
    }

    /// Zero-allocation variant of [`Self::hold`] that reuses a caller-provided scratch queue.
    pub fn hold_into(&self, feet: &[u8], depth: &mut [u8], queue: &mut Vec<u16>) -> usize {
        #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
        return crate::ffi::hold_into(&self.first, &self.to, &self.cost, &self.limit, feet, depth, queue);
        #[cfg(not(all(feature = "c-kernels", not(target_arch = "wasm32"))))]
        {
            let _ = queue;
            self.hold_rust(feet, depth)
        }
    }

    /// Pure-Rust reference implementation of the structural support search.
    pub fn hold_rust(&self, feet: &[u8], depth: &mut [u8]) -> usize {
        let (mut now, mut next, mut held) =
            (Vec::with_capacity(feet.len()), Vec::with_capacity(feet.len()), 0);
        for (i, f) in feet.iter().enumerate() {
            depth[i] = NEVER;
            if *f == ROOTED {
                depth[i] = 0;
                now.push(i);
            }
        }
        for d in 0..NEVER - 1 {
            // What rests on something is as deep as it, so the list grows while it is read.
            // Each part enters it twice at most: from the round before, and from this one.
            let mut k = 0;
            while k < now.len().min(2 * feet.len()) {
                let i = now[k];
                k += 1;
                if depth[i] != d {
                    continue;
                }
                held += 1;
                for e in self.first[i] as usize..self.first[i + 1] as usize {
                    let (j, far) = (self.to[e] as usize, d.saturating_add(self.cost[e]));
                    if feet[j] != GONE && far <= self.limit[j] && far < depth[j] {
                        depth[j] = far;
                        if far == d {
                            now.push(j);
                        } else {
                            next.push(j);
                        }
                    }
                }
            }
            now.clear();
            std::mem::swap(&mut now, &mut next);
            if now.is_empty() {
                break;
            }
        }
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two posts of two parts with a beam of five on them.
    fn gate() -> Struts {
        let mut edges = vec![(0, 2, 0), (1, 3, 0), (2, 4, 0), (3, 8, 0)];
        edges.extend((4..8).flat_map(|i| [(i, i + 1, 1), (i + 1, i, 1)]));
        let mut s = Struts::new(9, &edges);
        s.feet[..2].fill(ROOTED);
        s
    }

    #[test]
    fn a_beam_falls_from_where_nothing_holds_it() {
        let s = gate();
        let mut depth = vec![0; 9];
        assert_eq!(s.hold(&s.feet, &mut depth), 9);
        assert_eq!(depth, [0, 0, 0, 0, 0, 1, 2, 1, 0]);
        let mut feet = s.feet.clone();
        feet[3] = GONE;
        assert_eq!(s.hold(&feet, &mut depth), 6);
        assert_eq!(depth, [0, 0, 0, NEVER, 0, 1, 2, NEVER, NEVER]);
        feet[0] = GONE;
        assert_eq!(s.hold(&feet, &mut depth), 1);
    }

    #[cfg(all(feature = "c-kernels", not(target_arch = "wasm32")))]
    #[test]
    fn c17_and_rust_find_the_same() {
        // Simple deterministic xorshift64 so wiel_physics needs no `rand` dependency.
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next_u64 = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut queue = Vec::new();
        for _ in 0..200 {
            let n = (next_u64() % 299 + 1) as u16;
            let m = (next_u64() as usize) % (n as usize * 5 + 1);
            let edges: Vec<_> = (0..m)
                .map(|_| {
                    (
                        (next_u64() % n as u64) as u16,
                        (next_u64() % n as u64) as u16,
                        (next_u64() & 1) as u8,
                    )
                })
                .collect();
            let mut s = Struts::new(n as usize, &edges);
            for f in &mut s.feet {
                *f = [THERE, THERE, THERE, ROOTED][(next_u64() & 3) as usize];
            }
            for l in &mut s.limit {
                *l = (next_u64() % 6) as u8;
            }
            for _ in 0..8 {
                let cut = next_u64() % 80;
                let feet: Vec<u8> = s
                    .feet
                    .iter()
                    .map(|f| if next_u64() % 100 < cut { GONE } else { *f })
                    .collect();
                let (mut a, mut b, mut c) =
                    (vec![7; feet.len()], vec![9; feet.len()], vec![5; feet.len()]);
                assert_eq!(s.hold(&feet, &mut a), s.hold_rust(&feet, &mut b));
                assert_eq!(s.hold_into(&feet, &mut c, &mut queue), s.hold_rust(&feet, &mut b));
                assert_eq!(a, b);
                assert_eq!(c, b);
            }
        }
    }
}
