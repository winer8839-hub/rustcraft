//! Тестовый мир этапа 1-2: холмистая карта из кубов + один оранжевый маркер-куб.
//! Скрытые грани не создаются.
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
}

pub const SIZE: i32 = 48;

fn height(x: i32, z: i32) -> i32 {
    let (xf, zf) = (x as f32, z as f32);
    let h = 6.0 + 3.0 * (xf * 0.21).sin() + 3.0 * (zf * 0.17).cos() + 1.5 * ((xf + zf) * 0.4).sin();
    (h.round() as i32).max(1)
}

fn marker() -> (i32, i32, i32) {
    let (x, z) = (SIZE / 2, SIZE / 2);
    (x, height(x, z) + 1, z)
}

fn solid(x: i32, y: i32, z: i32) -> bool {
    (y >= 0 && y <= height(x, z)) || (x, y, z) == marker()
}

fn color(x: i32, y: i32, z: i32, top_face: bool) -> [f32; 3] {
    if (x, y, z) == marker() {
        return [0.95, 0.45, 0.15];
    }
    let h = height(x, z);
    if y == h {
        if top_face {
            return if h <= 3 {
                [0.85, 0.80, 0.55]
            } else if h >= 9 {
                [0.62, 0.62, 0.66]
            } else {
                [0.36, 0.68, 0.30]
            };
        }
        return [0.55, 0.38, 0.24];
    }
    if y >= h - 2 { [0.55, 0.38, 0.24] } else { [0.50, 0.50, 0.52] }
}

/// (нормаль, 4 угла против часовой стрелки снаружи, затенение)
const FACES: [([i32; 3], [[f32; 3]; 4], f32); 6] = [
    ([1, 0, 0], [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.], [1., 0., 1.]], 0.80),
    ([-1, 0, 0], [[0., 0., 1.], [0., 1., 1.], [0., 1., 0.], [0., 0., 0.]], 0.80),
    ([0, 1, 0], [[0., 1., 1.], [1., 1., 1.], [1., 1., 0.], [0., 1., 0.]], 1.00),
    ([0, -1, 0], [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]], 0.50),
    ([0, 0, 1], [[1., 0., 1.], [1., 1., 1.], [0., 1., 1.], [0., 0., 1.]], 0.70),
    ([0, 0, -1], [[0., 0., 0.], [0., 1., 0.], [1., 1., 0.], [1., 0., 0.]], 0.70),
];

pub fn build_mesh() -> (Vec<Vertex>, Vec<u32>) {
    let mut verts: Vec<Vertex> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let m = marker();
    let mut emit = |x: i32, y: i32, z: i32| {
        for (n, corners, shade) in FACES.iter() {
            if solid(x + n[0], y + n[1], z + n[2]) {
                continue;
            }
            let c = color(x, y, z, n[1] == 1);
            let base = verts.len() as u32;
            for k in corners {
                verts.push(Vertex {
                    pos: [x as f32 + k[0], y as f32 + k[1], z as f32 + k[2]],
                    color: [c[0] * shade, c[1] * shade, c[2] * shade],
                });
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    };
    for x in 0..SIZE {
        for z in 0..SIZE {
            for y in 0..=height(x, z) {
                emit(x, y, z);
            }
        }
    }
    emit(m.0, m.1, m.2);
    (verts, idx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    #[test]
    fn winding_is_ccw_from_outside() {
        for (n, c, _) in FACES.iter() {
            let p: Vec<Vec3> = c.iter().map(|v| Vec3::from(*v)).collect();
            let normal = (p[1] - p[0]).cross(p[2] - p[0]);
            assert!(normal.dot(Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32)) > 0.0);
        }
    }

    #[test]
    fn mesh_is_not_empty_and_indices_valid() {
        let (v, i) = build_mesh();
        assert!(!v.is_empty() && i.len() % 3 == 0);
        assert!(i.iter().all(|&k| (k as usize) < v.len()));
    }
}
