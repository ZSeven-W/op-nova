//! Optional model interchange for tapered and organic geometry. Dimensions,
//! device budgets and colors are validated before emitting an embedded GLB.
use super::*;
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    #[serde(default)]
    id: String,
    #[serde(default)]
    at: [f32; 3],
    #[serde(default)]
    rotate: [f32; 3],
    #[serde(default)]
    finish: String,
    color: String,
    #[serde(default)]
    sides: Option<usize>,
    sections: Vec<Vec<f32>>,
}
fn warning() -> &'static str {
    tr("模型回复应是对象", "Expected a model object")
}
fn color(s: &str) -> Result<u32> {
    let html = s.strip_prefix('#').context(warning())?;
    ensure!(html.len() == 6 && html.chars().all(|c| c.is_ascii_hexdigit()), "{}", warning());
    Ok(u32::from_str_radix(html, 16)?)
}

pub fn loft_model(name: &str, profiles: &serde_json::Value) -> Result<Vec<u8>> {
    let profiles = profiles.as_array().context(warning())?;
    ensure!((1..=64).contains(&profiles.len()), "{}", warning());
    let mut mesh = Sculpt::default();
    let mut vertex_count = 0;
    for item in profiles {
        let s: Profile = serde_json::from_value(item.clone())?;
        let sides = s.sides.unwrap_or(16);
        ensure!(
            s.id.len() <= 128
                && (3..=32).contains(&sides)
                && (2..=32).contains(&s.sections.len())
                && s.at.iter().all(|n| n.is_finite() && n.abs() <= 512.)
                && s.rotate.iter().all(|n| n.is_finite() && n.abs() <= 3600.),
            "{}",
            warning()
        );
        vertex_count += sides * (s.sections.len() + 2) + 2;
        ensure!(vertex_count <= 32_000, tr("3D 场景的几何体过多", "3D scene exceeds geometry budget"));
        let mut rows = Vec::with_capacity(s.sections.len());
        for r in s.sections {
            ensure!(
                (3..=5).contains(&r.len()) && r.iter().all(|v| v.is_finite() && v.abs() <= 512.),
                "{}",
                warning()
            );
            rows.push([
                r[0],
                r[1],
                r[2],
                r.get(3).copied().unwrap_or_default(),
                r.get(4).copied().unwrap_or_default(),
            ]);
        }
        let mat = match s.finish.as_str() {
            "paint" | "" => Paint,
            "metal" => Alloy,
            "glass" => Glass,
            "light" => Light,
            "matte" => Matte,
            _ => anyhow::bail!("{}", warning()),
        };
        let [x, y, z] = s.rotate.map(f32::to_radians);
        let transform = Mat4::from_translation(s.at.into()) * roll(z) * yaw(y) * pitch(x);
        let shape = Mesh3d::loft_z(&rows, sides).map_err(anyhow::Error::msg)?;
        let ink = color(&s.color)?;
        mesh.add(mat, &shape, transform, |_, _| ink);
    }
    Ok(glb::encode(name, &mesh))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn generated_profiles_are_real_colored_glbs_with_bounded_geometry() -> Result<()> {
        let spec = json!({"id":"shell","color":"#32bcf5","sections":[[-3,0.15,0.2],[0,1,0.7,0.5,0.0],[1,0.7,0.2]]});
        let file = loft_model("Shell", &json!([spec]))?;
        let parsed = crate::imported::load(&file)?;
        assert!(parsed.triangles > 50);
        assert_eq!(parsed.pieces[0].mesh.colors().unwrap()[0], [50, 188, 245, 0]);
        assert!(loft_model("Shell", &json!(vec![spec; 65])).is_err());
        for invalid in [
            json!([]),
            json!([{"color":"#aa0000","sections":[[0,1,2],[0,1,3]]}]),
            json!([{"color":"#ffffff","sections":[[0,1,-1],[1,1,3]]}]),
        ] {
            assert!(loft_model("Bad", &invalid).is_err());
        }
        Ok(())
    }
}
