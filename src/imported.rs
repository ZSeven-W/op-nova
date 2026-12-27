//! Project-contained glTF assets retain their original bytes and textures.
use crate::i18n::tr;
use anyhow::{Context, Result, ensure};
use jian_ui::scene3d::{Mat4, Model3d, Object3d, Playback3d, Vec3};
pub struct Imported {
    pub pieces: Vec<Object3d>,
    pub names: Vec<String>,
    pub triangles: usize,
    pub clips: usize,
    pub swimming: std::sync::OnceLock<Vec<Object3d>>,
}
pub fn external(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".glb") || lower.ends_with(".gltf")
}
pub fn load(bytes: &[u8]) -> Result<Imported> {
    let model = Model3d::from_bytes(bytes).map_err(anyhow::Error::msg).context(tr(
        "请使用自包含、未压缩的 GLB 或 glTF 2.0",
        "Use a self-contained, uncompressed GLB or glTF 2.0 file",
    ))?;
    let mut pieces =
        model.pose(0, Mat4::IDENTITY, None, 0., Playback3d::Once).map_err(anyhow::Error::msg)?;
    let mut low = Vec3::splat(f32::INFINITY);
    let mut high = -low;
    let mut triangles = 0;
    for o in &pieces {
        triangles += o.mesh.indices().len() / 3;
        ensure!(
            triangles <= 1_500_000,
            tr("请简化至 150 万个三角面以内", "Reduce the mesh to 1.5 million triangles or fewer")
        );
        for p in o.mesh.positions() {
            let point = o.transform.transform_point3((*p).into());
            ensure!(point.is_finite(), tr("模型包含无效坐标", "Invalid model coordinates"));
            low = low.min(point);
            high = high.max(point);
        }
    }
    let size = (high - low).max_element();
    ensure!(
        triangles > 0 && size.is_finite() && size > 1e-7,
        tr("空模型或尺寸无效", "Empty model or invalid size")
    );
    let fit = Mat4::from_scale(Vec3::splat(258. / size)) * Mat4::from_translation(-(low + high) * 0.5);
    for (o, name) in pieces.iter_mut().zip(model.part_names()) {
        o.transform = fit * o.transform;
        // Nova-generated models use a named set of finishes. Imported meshes
        // without those names keep their authored appearance.
        let (metallic, roughness, emission) = match name {
            "Nova Ceramic" => (0.18, 0.39, 0.),
            "Nova Alloy" => (0.46, 0.41, 0.),
            "Nova Crystal" => (0.41, 0.23, 0.14),
            "Nova Lights" => (0., 0.57, 0.88),
            "Nova Matte" => (0., 0.74, 0.),
            _ => continue,
        };
        o.mesh = o
            .mesh
            .clone()
            .with_finish(jian_ui::scene3d::Finish3d {
                metallic,
                roughness,
                emission,
                opacity: 1.,
                normal_scale: 1.,
                normal_map: None,
            })
            .map_err(anyhow::Error::msg)?;
    }
    Ok(Imported {
        pieces,
        swimming: Default::default(),
        triangles,
        clips: model.clips().len(),
        names: model.part_names().map(str::to_owned).collect(),
    })
}
