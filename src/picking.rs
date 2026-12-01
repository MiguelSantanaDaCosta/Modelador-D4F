//! Raios do cursor: seleção e posicionamento nas faces da peça.
use crate::{
    mold,
    sketch::{Shape, ViewKind},
    solid::Solid,
};
use glam::{Mat4, Vec2, Vec3};

#[derive(Clone, Copy)]
pub struct Ray {
    pub origin: Vec3,
    pub dir: Vec3,
}

impl Ray {
    pub fn from_ndc(vp: Mat4, ndc: Vec2) -> Self {
        let inv = vp.inverse();
        let point = |z| {
            let p = inv * ndc.extend(z).extend(1.0);
            p.truncate() / p.w
        };
        let origin = point(-1.0);
        Self {
            origin,
            dir: (point(1.0) - origin).normalize(),
        }
    }

    pub fn plane(self, axis: usize, coordinate: f32) -> Option<Vec3> {
        if self.dir[axis].abs() < 1e-6 {
            return None;
        }
        let t = (coordinate - self.origin[axis]) / self.dir[axis];
        (t >= 0.0).then_some(self.origin + t * self.dir)
    }

    pub fn bounds(self, lo: Vec3, hi: Vec3) -> Option<f32> {
        let (mut near, mut far) = (0.0f32, f32::INFINITY);
        for axis in 0..3 {
            if self.dir[axis].abs() < 1e-6 {
                if self.origin[axis] < lo[axis] || self.origin[axis] > hi[axis] {
                    return None;
                }
            } else {
                let a = (lo[axis] - self.origin[axis]) / self.dir[axis];
                let b = (hi[axis] - self.origin[axis]) / self.dir[axis];
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
        }
        (near <= far).then_some(near)
    }

    pub fn solid(self, solid: &Solid) -> Option<(Vec3, Vec3)> {
        let mut nearest = f32::INFINITY;
        let mut normal = Vec3::ZERO;
        for tri in &solid.tris {
            let [a, b, c] = tri.map(|i| solid.verts[i as usize]);
            let (e1, e2) = (b - a, c - a);
            let p = self.dir.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-7 {
                continue;
            }
            let tvec = self.origin - a;
            let u = tvec.dot(p) / det;
            let q = tvec.cross(e1);
            let v = self.dir.dot(q) / det;
            let t = e2.dot(q) / det;
            if u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001 && t >= 0.0 && t < nearest {
                nearest = t;
                normal = e1.cross(e2).normalize_or_zero();
            }
        }
        nearest
            .is_finite()
            .then_some((self.origin + self.dir * nearest, normal))
    }

    pub fn shape(self, view: ViewKind, shape: &Shape) -> Option<f32> {
        let (a, b) = shape.span?;
        [a, b]
            .into_iter()
            .filter_map(|depth| {
                let p = self.plane(view.depth_axis(), depth)?;
                shape
                    .contains(mold::view_point(view, p))
                    .then_some(p.distance(self.origin))
            })
            .min_by(f32::total_cmp)
    }
}

pub fn face_view(normal: Vec3) -> ViewKind {
    let n = normal.abs();
    if n.y >= n.x && n.y >= n.z {
        ViewKind::Top
    } else if n.x >= n.z {
        ViewKind::Right
    } else {
        ViewKind::Front
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raio_paralelo_na_face_e_plano_atras() {
        let r = Ray {
            origin: Vec3::new(0.0, 0.0, 10.0),
            dir: -Vec3::Z,
        };
        assert_eq!(r.bounds(Vec3::ZERO, Vec3::ONE), Some(9.0));
        assert!(r.plane(2, 11.0).is_none());
        assert_eq!(r.plane(2, 2.0).unwrap(), Vec3::new(0.0, 0.0, 2.0));
    }
}
