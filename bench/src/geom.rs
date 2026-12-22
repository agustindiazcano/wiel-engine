//! Shared procedural geometry. Both Wiel and Three.js consume these exact vertex/index arrays.
use crate::engine::types::{MeshData, Vertex, MAT_PLAIN};

/// Unit-radius UV sphere (smooth normals). `seg` longitudes x `rings` latitudes.
pub fn sphere(seg: u32, rings: u32) -> MeshData {
    let mut v = Vec::new();
    let mut idx: Vec<u16> = Vec::new();
    for r in 0..=rings {
        let phi = std::f32::consts::PI * r as f32 / rings as f32;
        for s in 0..=seg {
            let th = std::f32::consts::TAU * s as f32 / seg as f32;
            let n = [phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin()];
            v.push(Vertex::pack_full(n, n, [1.0, 1.0, 1.0], 0, MAT_PLAIN));
        }
    }
    for r in 0..rings {
        for s in 0..seg {
            let a = (r * (seg + 1) + s) as u16;
            let b = a + (seg + 1) as u16;
            idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    MeshData { vertices: v, indices: idx }
}

/// Cube with half extent 1 (flat normals, CCW outward).
pub fn cube() -> MeshData {
    let faces: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
        ([-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        ([0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
    ];
    let mut v = Vec::new();
    let mut idx: Vec<u16> = Vec::new();
    for (n, u, w) in faces {
        let base = v.len() as u16;
        for (su, sw) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let p = [
                n[0] + u[0] * su + w[0] * sw,
                n[1] + u[1] * su + w[1] * sw,
                n[2] + u[2] * su + w[2] * sw,
            ];
            v.push(Vertex::pack_full(p, n, [1.0, 1.0, 1.0], 0, MAT_PLAIN));
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    // Fix winding so that (u x w) . n > 0 faces are CCW; verify by flipping when needed.
    for tri in idx.chunks_mut(3) {
        let p = |i: u16| {
            let q = v[i as usize].position;
            glam::Vec3::from(q)
        };
        let n = glam::Vec3::from([
            v[tri[0] as usize].normal[0] as f32,
            v[tri[0] as usize].normal[1] as f32,
            v[tri[0] as usize].normal[2] as f32,
        ]);
        let c = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
        if c.dot(n) < 0.0 {
            tri.swap(1, 2);
        }
    }
    MeshData { vertices: v, indices: idx }
}

/// Horizontal grid of `n x n` quads over [-1,1]^2 on y=0 (normal +Y); used for water / sea.
pub fn grid(n: u32) -> MeshData {
    let mut v = Vec::new();
    let mut idx: Vec<u16> = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let x = i as f32 / n as f32 * 2.0 - 1.0;
            let z = j as f32 / n as f32 * 2.0 - 1.0;
            v.push(Vertex::pack_full([x, 0.0, z], [0.0, 1.0, 0.0], [1.0, 1.0, 1.0], 0, MAT_PLAIN));
        }
    }
    let w = n + 1;
    for j in 0..n {
        for i in 0..n {
            let a = (j * w + i) as u16;
            let b = a + 1;
            let c = a + w as u16;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    MeshData { vertices: v, indices: idx }
}
