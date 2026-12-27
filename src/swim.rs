//! Rigid head and progressive caudal wave for a +X-facing fish.
//! Weights live on immutable GLB geometry. Only 17 joint transforms change.
use crate::imported::Imported;
use anyhow::{Result, ensure};
use jian_ui::scene3d::{Mat4, Object3d, Quat, Vec3, VertexWeights};

const BONES: usize = 17;
const SPAN: f32 = 258.;
fn displacement(t: f32, phase: f32) -> Vec3 {
    let f = ((t - 0.2) / 0.8).max(0.).powi(2);
    let (s, c) = (phase - 5.5 * t).sin_cos();
    Vec3::new(0.025 * (1. - c * c), 0.068 * s, 0.143 * c) * (f * SPAN)
}

impl Imported {
    pub fn swimming_parts(&self) -> Result<&[Object3d]> {
        if let Some(parts) = self.swimming.get() {
            return Ok(parts);
        }
        ensure!(
            self.pieces.iter().map(|p| p.mesh.positions().len()).sum::<usize>() <= 250_000,
            crate::i18n::tr("3D 场景的几何体过多", "3D scene exceeds geometry budget")
        );
        let mut objects = self.pieces.clone();
        for o in &mut objects {
            ensure!(
                o.transform.inverse().is_finite(),
                crate::i18n::tr("模型变换无效", "Invalid model transform")
            );
            let weights = o
                .mesh
                .positions()
                .iter()
                .map(|&v| {
                    let x = o.transform.transform_point3(v.into()).x;
                    let u = (0.5 - x / SPAN).clamp(0., 1.) * (BONES - 1) as f32;
                    let i = (u as usize).min(BONES - 2);
                    let mut w = VertexWeights::single(i as u8);
                    w.push((i + 1) as u8, u - i as f32);
                    w
                })
                .collect::<Vec<_>>();
            o.mesh = o.mesh.clone().bind_skin(weights.into(), BONES).map_err(anyhow::Error::msg)?;
        }
        let _ = self.swimming.set(objects);
        Ok(self.swimming.get().unwrap())
    }
}

pub fn pose(object: &mut Object3d, phase: f32) -> Result<()> {
    let rest = object.transform;
    let inv = rest.inverse();
    let matrices: [Mat4; BONES] = std::array::from_fn(|j| {
        let t = j as f32 / (BONES - 1) as f32;
        let hinge = Vec3::X * ((0.5 - t) * SPAN);
        let slope = (displacement(t + 0.001, phase) - displacement(t - 0.001, phase)) / (0.002 * SPAN);
        let axis = (Vec3::X - slope).normalize();
        let turn = Quat::from_rotation_arc(Vec3::X, axis);
        let translation = hinge + displacement(t, phase) - turn * hinge;
        inv * Mat4::from_rotation_translation(turn, translation) * rest
    });
    object.mesh.pose_skin(&matrices).map_err(anyhow::Error::msg)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fish_pose_keeps_the_head_still_and_bends_the_tail() -> Result<()> {
        let fish = crate::imported::load(&crate::sculpt::Asset::Lionfish.glb())?;
        let parts = fish.swimming_parts()?;
        assert!(std::ptr::eq(parts, fish.swimming_parts()?));
        let mut head = 0;
        let mut tail = 0;
        for p in parts {
            let mut bent = p.clone();
            pose(&mut bent, 0.94)?;
            let (weights, palette) = bent.mesh.joints().unwrap();
            for (&v, w) in p.mesh.positions().iter().zip(weights) {
                let prev = p.transform.transform_point3(v.into());
                let next = (p.transform * w.weighted(palette).unwrap()).transform_point3(v.into());
                if prev.x > 100. {
                    assert!((next - prev).length() < 0.001);
                    head += 1;
                }
                if prev.x < -113. {
                    assert!((next - prev).length() > 4.);
                    tail += 1;
                }
            }
        }
        assert!(head > 0 && tail > 0);
        assert!(fish.pieces.iter().all(|p| p.mesh.joints().is_none()));
        Ok(())
    }
}
