//! Interchangeable glTF 2.0 solids. Colors use normalized 16-bit linear RGB
//! so the darks of the original sRGB paint survive a round trip.
use super::*;
use serde_json::{Value, json};

fn pack<T: IntoIterator<Item = u8>>(bytes: &mut Vec<u8>, views: &mut Vec<Value>, data: T) -> usize {
    let start = bytes.len();
    bytes.extend(data);
    views.push(json!({"buffer":0,"byteOffset":start,"byteLength":bytes.len()-start}));
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    views.len() - 1
}
fn linear(value: u32) -> u16 {
    let x = value as f32 / 255.;
    let l = if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) };
    (l * 65535.).round() as u16
}
pub(super) fn encode(name: &str, model: &Sculpt) -> Vec<u8> {
    let mut data = vec![];
    let mut views = vec![];
    let mut accessors = vec![];
    let mut primitives = vec![];
    let mut materials = vec![];
    let finishes = [
        ("Nova Ceramic", 0.22, 0.34),
        ("Nova Alloy", 0.66, 0.28),
        ("Nova Crystal", 0.45, 0.18),
        ("Nova Lights", 0., 0.64),
        ("Nova Matte", 0., 0.77),
    ];
    for (g, (label, metal, roughness)) in model.surfaces.iter().zip(finishes) {
        if g.vertices.is_empty() {
            continue;
        }
        let n = g.vertices.len();
        let low = g.vertices.iter().copied().reduce(Vec3::min).unwrap();
        let high = g.vertices.iter().copied().reduce(Vec3::max).unwrap();
        let xyz = |v: &Vec3| v.to_array().into_iter().flat_map(f32::to_le_bytes);
        let start = accessors.len();
        let v = pack(&mut data, &mut views, g.vertices.iter().flat_map(xyz));
        accessors.push(json!({"componentType":5126,"count":n,"bufferView":v,"type":"VEC3","min":low.to_array(),"max":high.to_array()}));
        let v = pack(&mut data, &mut views, g.normals.iter().flat_map(xyz));
        accessors.push(json!({"componentType":5126,"count":n,"bufferView":v,"type":"VEC3"}));
        let v = pack(
            &mut data,
            &mut views,
            g.colors.iter().flat_map(|&c| {
                [linear(c >> 16 & 255), linear(c >> 8 & 255), linear(c & 255), 65535]
                    .into_iter()
                    .flat_map(u16::to_le_bytes)
            }),
        );
        accessors
            .push(json!({"componentType":5123,"normalized":true,"count":n,"bufferView":v,"type":"VEC4"}));
        let v = pack(&mut data, &mut views, g.indices.iter().flat_map(|i| i.to_le_bytes()));
        accessors
            .push(json!({"componentType":5125,"count":g.indices.len(),"bufferView":v,"type":"SCALAR"}));
        primitives.push(json!({"attributes":{"POSITION":start,"NORMAL":start+1,"COLOR_0":start+2},"indices":start+3,"material":materials.len()}));
        materials.push(json!({"name":label,"doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":metal,"roughnessFactor":roughness}}));
    }
    let mut desc = serde_json::to_vec(&json!({
        "asset":{"version":"2.0","generator":"OP Nova"},"scene":0,
        "scenes":[{"nodes":[0]}],"nodes":[{"name":name,"mesh":0}],
        "meshes":[{"name":name,"primitives":primitives}],"materials":materials,
        "accessors":accessors,"bufferViews":views,"buffers":[{"byteLength":data.len()}]
    }))
    .unwrap();
    while !desc.len().is_multiple_of(4) {
        desc.push(b' ');
    }
    let mut out = b"glTF".to_vec();
    for n in [2, (28 + desc.len() + data.len()) as u32, desc.len() as u32, 0x4e4f534a] {
        out.extend(n.to_le_bytes())
    }
    out.extend(desc);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(0x004e4942u32.to_le_bytes());
    out.extend(data);
    out
}
