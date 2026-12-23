//! Chamfered plates cut from a side-view outline, with real through openings.

use super::builder::*;

type P = [f64; 2];

fn cross(a: P, b: P, c: P) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn area(p: &[P]) -> f64 {
    (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>() * 0.5
}

fn segments_cross(a: P, b: P, c: P, d: P) -> bool {
    cross(a, b, c) * cross(a, b, d) < 0.0 && cross(c, d, a) * cross(c, d, b) < 0.0
}

/// Ear clipping. All loops are counter-clockwise; holes are joined to the outline by bridges.
fn triangulate(outline: &[P], holes: &[Vec<P>]) -> Vec<[P; 3]> {
    let mut poly = outline.to_vec();
    let mut rest: Vec<Vec<P>> = holes.iter().map(|h| h.iter().rev().copied().collect()).collect();
    while !rest.is_empty() {
        let loops: Vec<&Vec<P>> = std::iter::once(&poly).chain(&rest).collect();
        let clear = |a: P, b: P| loops.iter().all(|l| (0..l.len()).all(|i| !segments_cross(a, b, l[i], l[(i + 1) % l.len()])));
        let mut best = (f64::MAX, 0, 0, 0);
        for (h, hole) in rest.iter().enumerate() {
            for (j, &q) in hole.iter().enumerate() {
                for (i, &p) in poly.iter().enumerate() {
                    let d = (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2);
                    // Vertices shared by a bridge appear twice: only one copy opens toward `q`.
                    let (e, f) = (poly[(i + poly.len() - 1) % poly.len()], poly[(i + 1) % poly.len()]);
                    let (l, r) = (cross(e, p, q) > 0.0, cross(p, f, q) > 0.0);
                    let inside = if cross(e, p, f) > 0.0 { l && r } else { l || r };
                    if d < best.0 && inside && clear(p, q) {
                        best = (d, i, h, j);
                    }
                }
            }
        }
        let (_, i, h, j) = best;
        let hole = rest.remove(h);
        let bridge: Vec<P> = hole[j..].iter().chain(&hole[..=j]).copied().chain([poly[i]]).collect();
        poly.splice(i + 1..i + 1, bridge);
    }
    let mut out = Vec::with_capacity(poly.len());
    while poly.len() > 2 {
        let n = poly.len();
        // The best shaped ear goes first, which avoids long slivers. `eps` decides whether a
        // vertex lying exactly on the ear's border blocks it.
        let find = |eps: f64| {
            (0..n)
                .filter_map(|i| {
                    let t = [poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]];
                    let c = cross(t[0], t[1], t[2]);
                    // Only reflex vertices can lie inside an ear.
                    let blocked = c <= 1e-9
                        || (0..n).any(|j| {
                            let q = poly[j];
                            !t.contains(&q) && cross(poly[(j + n - 1) % n], q, poly[(j + 1) % n]) <= 1e-9 && (0..3).all(|k| cross(t[k], t[(k + 1) % 3], q) >= eps)
                        });
                    let side = (0..3).map(|k| (t[k][0] - t[(k + 1) % 3][0]).powi(2) + (t[k][1] - t[(k + 1) % 3][1]).powi(2)).fold(0.0, f64::max);
                    (!blocked).then_some((c / side, i, t))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
        };
        let ear = find(-1e-9).or_else(|| find(1e-9));
        match ear {
            Some((_, i, t)) => {
                out.push(t);
                poly.remove(i);
            }
            // A vertex on a straight run covers no area.
            None => match (0..n).find(|&i| cross(poly[(i + n - 1) % n], poly[i], poly[(i + 1) % n]).abs() <= 1e-9) {
                Some(i) => drop(poly.remove(i)),
                None => break,
            },
        }
    }
    out
}

/// Plate centered on x = 0. Outline and holes are (z, y) loops, counter-clockwise.
/// `edge` colors the chamfers, where finishes wear first.
pub fn pierced(b: &mut MeshBuilder, outline: &[[f32; 2]], holes: &[Vec<[f32; 2]>], half: f32, bevel: f32, col: Rgb, edge: Rgb) {
    // Loop moved toward the solid side by `bevel` (`solid` = +1 when the solid is on the left).
    let inset = |l: &[[f32; 2]], solid: f32| -> Vec<[f32; 2]> {
        let n = l.len();
        (0..n)
            .map(|k| {
                let [p, a, c] = [l[k], l[(k + n - 1) % n], l[(k + 1) % n]].map(glam::Vec2::from);
                (p + (c - a).normalize_or(glam::Vec2::X).perp() * bevel * solid).to_array()
            })
            .collect()
    };
    let row = |l: &[[f32; 2]], x: f32| -> Vec<glam::Vec3> { l.iter().map(|&[z, y]| v3(x, y, z)).collect() };
    let w = half - bevel;
    let mut faces = Vec::new();
    for (k, l) in std::iter::once(outline).chain(holes.iter().map(|h| h.as_slice())).enumerate() {
        let i = inset(l, if k == 0 { 1.0 } else { -1.0 });
        // Separate strips keep the chamfer edges crisp while the corners stay smooth.
        b.skin(&[row(&i, -half), row(l, -w)], true, k == 0, edge);
        b.skin(&[row(l, -w), row(l, w)], true, k == 0, col);
        b.skin(&[row(l, w), row(&i, half)], true, k == 0, edge);
        // Millimeters: keeps the predicates well conditioned.
        faces.push(i.iter().map(|&[z, y]| [z as f64 * 1e3, y as f64 * 1e3]).collect::<Vec<P>>());
    }
    debug_assert!(faces.iter().all(|f| area(f) > 0.0), "loops must be counter-clockwise");
    for t in triangulate(&faces[0], &faces[1..]) {
        for s in [-1.0f32, 1.0] {
            let [p, q, r] = t.map(|[z, y]| v3(s * half, (y * 1e-3) as f32, (z * 1e-3) as f32));
            b.tri(p, q, r, col, v3(s, 0.0, 0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(c: f64, r: f64) -> Vec<P> {
        vec![[c - r, -r], [c + r, -r], [c + r, r], [c - r, r]]
    }

    #[test]
    fn triangles_cover_the_plate_and_leave_the_holes_open() {
        let outline = vec![[-40.0, -10.0], [40.0, -10.0], [40.0, 10.0], [0.0, 6.0], [-40.0, 10.0]];
        let holes = [square(-20.0, 3.0), square(0.0, 3.0), square(20.0, 3.0)];
        let tris = triangulate(&outline, &holes);
        let covered: f64 = tris.iter().map(|t| area(t)).sum();
        let expected = area(&outline) - holes.iter().map(|h| area(h)).sum::<f64>();
        assert!((covered - expected).abs() < 1e-6, "{covered} vs {expected}");
        for c in [-20.0, 0.0, 20.0] {
            assert!(!tris.iter().any(|t| (0..3).all(|k| cross(t[k], t[(k + 1) % 3], [c, 0.0]) > 0.0)));
        }
    }
}
