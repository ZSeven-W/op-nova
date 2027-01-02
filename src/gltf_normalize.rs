//! Zero-dependency glTF 2.0 / GLB normalizer for modern compressed assets:
//! - Decodes `EXT_meshopt_compression` (`ATTRIBUTES`, `TRIANGLES`, `INDICES`)
//!   with post-filters (`OCTAHEDRAL`, `QUATERNION`, `EXPONENTIAL`, `COLOR`).
//! - Dequantizes `KHR_mesh_quantization` vertex attributes (`NORMAL`, `POSITION`,
//!   `TEXCOORD_*`) to standard IEEE-754 `f32` so downstream loaders and WebGL
//!   exporters consume a clean, self-contained uncompressed GLB 2.0.
//!
//! Codec algorithms follow the Khronos `EXT_meshopt_compression` specification
//! and Arseny Kapoulkine's MIT-licensed `meshoptimizer` bitstream format.

use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::borrow::Cow;

const VERTEX_HEADER: u8 = 0xa0;
const INDEX_HEADER: u8 = 0xe0;
const SEQUENCE_HEADER: u8 = 0xd0;
const BYTE_GROUP_SIZE: usize = 16;
const VERTEX_BLOCK_SIZE_BYTES: usize = 8192;
const VERTEX_BLOCK_MAX_SIZE: usize = 256;

const BITS_V0: [u8; 4] = [0, 2, 4, 8];
const BITS_V1: [u8; 5] = [0, 1, 2, 4, 8];

fn vertex_block_size(vertex_size: usize) -> usize {
    let result = (VERTEX_BLOCK_SIZE_BYTES / vertex_size) & !(BYTE_GROUP_SIZE - 1);
    result.min(VERTEX_BLOCK_MAX_SIZE).max(BYTE_GROUP_SIZE)
}

#[inline]
fn unzigzag_u8(v: u8) -> u8 {
    0u8.wrapping_sub(v & 1) ^ (v >> 1)
}

#[inline]
fn unzigzag_u16(v: u16) -> u16 {
    0u16.wrapping_sub(v & 1) ^ (v >> 1)
}

fn decode_bytes_group(data: &[u8], pos: &mut usize, out: &mut [u8], bits: u8) -> Result<()> {
    match bits {
        0 => {
            out.fill(0);
            Ok(())
        }
        1 => {
            ensure!(*pos + 2 <= data.len(), "meshopt vertex group truncated");
            let b0 = data[*pos];
            let b1 = data[*pos + 1];
            let mut var_pos = *pos + 2;
            for (chunk_idx, raw) in [b0, b1].into_iter().enumerate() {
                let mut byte = raw.reverse_bits();
                for j in 0..8 {
                    let enc = byte >> 7;
                    byte <<= 1;
                    out[chunk_idx * 8 + j] = if enc == 1 {
                        ensure!(var_pos < data.len(), "meshopt vertex var truncated");
                        let v = data[var_pos];
                        var_pos += 1;
                        v
                    } else {
                        0
                    };
                }
            }
            *pos = var_pos;
            Ok(())
        }
        2 => {
            ensure!(*pos + 4 <= data.len(), "meshopt vertex group truncated");
            let hdr = [data[*pos], data[*pos + 1], data[*pos + 2], data[*pos + 3]];
            let mut var_pos = *pos + 4;
            for (ci, mut byte) in hdr.into_iter().enumerate() {
                for j in 0..4 {
                    let enc = byte >> 6;
                    byte <<= 2;
                    out[ci * 4 + j] = if enc == 3 {
                        ensure!(var_pos < data.len(), "meshopt vertex var truncated");
                        let v = data[var_pos];
                        var_pos += 1;
                        v
                    } else {
                        enc
                    };
                }
            }
            *pos = var_pos;
            Ok(())
        }
        4 => {
            ensure!(*pos + 8 <= data.len(), "meshopt vertex group truncated");
            let mut var_pos = *pos + 8;
            for ci in 0..8 {
                let mut byte = data[*pos + ci];
                for j in 0..2 {
                    let enc = byte >> 4;
                    byte <<= 4;
                    out[ci * 2 + j] = if enc == 15 {
                        ensure!(var_pos < data.len(), "meshopt vertex var truncated");
                        let v = data[var_pos];
                        var_pos += 1;
                        v
                    } else {
                        enc
                    };
                }
            }
            *pos = var_pos;
            Ok(())
        }
        8 => {
            ensure!(*pos + BYTE_GROUP_SIZE <= data.len(), "meshopt vertex literal truncated");
            out.copy_from_slice(&data[*pos..*pos + BYTE_GROUP_SIZE]);
            *pos += BYTE_GROUP_SIZE;
            Ok(())
        }
        _ => bail!("meshopt invalid bit length"),
    }
}

fn decode_bytes(data: &[u8], pos: &mut usize, out: &mut [u8], bits: &[u8]) -> Result<()> {
    let groups = out.len() / BYTE_GROUP_SIZE;
    let header_size = groups.div_ceil(4);
    ensure!(*pos + header_size <= data.len(), "meshopt byte header truncated");
    let header_start = *pos;
    *pos += header_size;
    for g in 0..groups {
        let bitsk = ((data[header_start + g / 4] >> ((g % 4) * 2)) & 3) as usize;
        let b = *bits.get(bitsk).context("meshopt bit table out of range")?;
        decode_bytes_group(data, pos, &mut out[g * BYTE_GROUP_SIZE..(g + 1) * BYTE_GROUP_SIZE], b)?;
    }
    Ok(())
}

fn decode_deltas4_u8(buf: &[u8], out: &mut [u8], vertex_count: usize, vertex_size: usize, last: &[u8]) {
    for k in 0..4 {
        let mut p = last[k];
        let src = &buf[k * vertex_count..];
        for (i, &enc) in src.iter().take(vertex_count).enumerate() {
            let v = unzigzag_u8(enc).wrapping_add(p);
            out[i * vertex_size + k] = v;
            p = v;
        }
    }
}

fn decode_deltas4_u16(buf: &[u8], out: &mut [u8], vertex_count: usize, vertex_size: usize, last: &[u8]) {
    for k in (0..4).step_by(2) {
        let mut p = u16::from_le_bytes([last[k], last[k + 1]]);
        let src = &buf[k * vertex_count..];
        for i in 0..vertex_count {
            let enc = u16::from_le_bytes([src[i], src[i + vertex_count]]);
            let v = unzigzag_u16(enc).wrapping_add(p);
            let bytes = v.to_le_bytes();
            out[i * vertex_size + k] = bytes[0];
            out[i * vertex_size + k + 1] = bytes[1];
            p = v;
        }
    }
}

fn decode_deltas4_u32_xor(
    buf: &[u8],
    out: &mut [u8],
    vertex_count: usize,
    vertex_size: usize,
    last: &[u8],
    rot: u32,
) {
    let mut p = u32::from_le_bytes([last[0], last[1], last[2], last[3]]);
    for i in 0..vertex_count {
        let raw = u32::from_le_bytes([
            buf[i],
            buf[i + vertex_count],
            buf[i + vertex_count * 2],
            buf[i + vertex_count * 3],
        ]);
        let v = raw.rotate_left(rot) ^ p;
        out[i * vertex_size..i * vertex_size + 4].copy_from_slice(&v.to_le_bytes());
        p = v;
    }
}

fn decode_vertex_buffer(vertex_count: usize, vertex_size: usize, encoded: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        vertex_size > 0 && vertex_size <= 256 && vertex_size.is_multiple_of(4),
        "meshopt invalid vertex stride {vertex_size}"
    );
    ensure!(!encoded.is_empty(), "meshopt empty vertex stream");
    let header = encoded[0];
    ensure!((header & 0xf0) == VERTEX_HEADER, "meshopt bad vertex header");
    let version = (header & 0x0f) as usize;
    ensure!(version <= 1, "meshopt unsupported vertex version {version}");

    let tail_size = vertex_size + if version == 0 { 0 } else { vertex_size / 4 };
    let tail_size_min = if version == 0 { 32 } else { 24 };
    let tail_size_pad = tail_size.max(tail_size_min);
    ensure!(encoded.len() >= 1 + tail_size_pad, "meshopt vertex stream shorter than tail");

    let tail = &encoded[encoded.len() - tail_size..];
    let mut last_vertex = [0u8; 256];
    last_vertex[..vertex_size].copy_from_slice(&tail[..vertex_size]);
    let channels = if version == 0 { &[][..] } else { &tail[vertex_size..] };

    let block_max = vertex_block_size(vertex_size);
    let mut out = vec![0u8; vertex_count * vertex_size];
    let mut pos = 1usize;
    let mut scratch = vec![0u8; VERTEX_BLOCK_MAX_SIZE * 4];
    let mut offset = 0usize;

    while offset < vertex_count {
        let count = (vertex_count - offset).min(block_max);
        let aligned = (count + BYTE_GROUP_SIZE - 1) & !(BYTE_GROUP_SIZE - 1);
        let control_size = if version == 0 { 0 } else { vertex_size / 4 };
        ensure!(pos + control_size <= encoded.len(), "meshopt control bytes truncated");
        let control_start = pos;
        pos += control_size;

        let block_out = &mut out[offset * vertex_size..(offset + count) * vertex_size];
        for k in (0..vertex_size).step_by(4) {
            let ctrl_byte = if version == 0 { 0 } else { encoded[control_start + k / 4] };
            for j in 0..4 {
                let ctrl = ((ctrl_byte >> (j * 2)) & 3) as usize;
                let dst = &mut scratch[j * count..j * count + aligned];
                if ctrl == 3 {
                    ensure!(pos + count <= encoded.len(), "meshopt literal channel truncated");
                    dst[..count].copy_from_slice(&encoded[pos..pos + count]);
                    pos += count;
                } else if ctrl == 2 {
                    dst[..count].fill(0);
                } else {
                    let table: &[u8] = if version == 0 { &BITS_V0 } else { &BITS_V1[ctrl..ctrl + 4] };
                    decode_bytes(encoded, &mut pos, dst, table)?;
                }
            }

            let channel = if version == 0 { 0 } else { channels[k / 4] };
            match channel & 3 {
                0 => decode_deltas4_u8(
                    &scratch,
                    &mut block_out[k..],
                    count,
                    vertex_size,
                    &last_vertex[k..k + 4],
                ),
                1 => decode_deltas4_u16(
                    &scratch,
                    &mut block_out[k..],
                    count,
                    vertex_size,
                    &last_vertex[k..k + 4],
                ),
                2 => {
                    let rot = (32u32.wrapping_sub((channel >> 4) as u32)) & 31;
                    decode_deltas4_u32_xor(
                        &scratch,
                        &mut block_out[k..],
                        count,
                        vertex_size,
                        &last_vertex[k..k + 4],
                        rot,
                    );
                }
                _ => bail!("meshopt invalid channel mode"),
            }
        }
        last_vertex[..vertex_size]
            .copy_from_slice(&block_out[(count - 1) * vertex_size..count * vertex_size]);
        offset += count;
    }

    ensure!(
        encoded.len() - pos == tail_size_pad,
        "meshopt vertex trailing length mismatch ({} != {tail_size_pad})",
        encoded.len() - pos
    );
    Ok(out)
}

#[inline]
fn decode_vbyte(data: &[u8], pos: &mut usize) -> Result<u32> {
    ensure!(*pos < data.len(), "meshopt vbyte truncated");
    let lead = data[*pos];
    *pos += 1;
    if lead < 128 {
        return Ok(lead as u32);
    }
    let mut result = (lead & 127) as u32;
    let mut shift = 7u32;
    for _ in 0..4 {
        ensure!(*pos < data.len(), "meshopt vbyte continuation truncated");
        let group = data[*pos];
        *pos += 1;
        result |= ((group & 127) as u32) << shift;
        shift += 7;
        if group < 128 {
            break;
        }
    }
    Ok(result)
}

#[inline]
fn decode_index_delta(data: &[u8], pos: &mut usize, last: u32) -> Result<u32> {
    let v = decode_vbyte(data, pos)?;
    let d = (v >> 1) ^ 0u32.wrapping_sub(v & 1);
    Ok(last.wrapping_add(d))
}

#[inline]
fn push_edge_fifo(fifo: &mut [[u32; 2]; 16], a: u32, b: u32, offset: &mut usize) {
    fifo[*offset] = [a, b];
    *offset = (*offset + 1) & 15;
}

#[inline]
fn push_vertex_fifo(fifo: &mut [u32; 16], v: u32, offset: &mut usize, cond: bool) {
    fifo[*offset] = v;
    *offset = (*offset + usize::from(cond)) & 15;
}

#[inline]
fn write_index(out: &mut Vec<u8>, index_size: usize, v: u32) {
    if index_size == 2 {
        out.extend_from_slice(&(v as u16).to_le_bytes());
    } else {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn decode_index_buffer(index_count: usize, index_size: usize, encoded: &[u8]) -> Result<Vec<u8>> {
    ensure!(index_count.is_multiple_of(3), "meshopt triangle count not multiple of 3");
    ensure!(index_size == 2 || index_size == 4, "meshopt invalid index size {index_size}");
    let tri_count = index_count / 3;
    ensure!(encoded.len() >= 1 + tri_count + 16, "meshopt index buffer truncated");
    ensure!((encoded[0] & 0xf0) == INDEX_HEADER, "meshopt bad index header");
    let version = encoded[0] & 0x0f;
    ensure!(version <= 1, "meshopt unsupported index version {version}");

    let mut edge_fifo = [[u32::MAX; 2]; 16];
    let mut vertex_fifo = [u32::MAX; 16];
    let mut edge_off = 0usize;
    let mut vertex_off = 0usize;
    let mut next = 0u32;
    let mut last = 0u32;
    let fecmax = if version >= 1 { 13u8 } else { 15u8 };

    let code_end = 1 + tri_count;
    let data_safe_end = encoded.len() - 16;
    let codeaux_table = &encoded[data_safe_end..];
    let mut data_pos = code_end;
    let mut out = Vec::with_capacity(index_count * index_size);

    for &codetri in &encoded[1..code_end] {
        if codetri < 0xf0 {
            let fe = (codetri >> 4) as usize;
            let [a, b] = edge_fifo[edge_off.wrapping_sub(1).wrapping_sub(fe) & 15];
            let fec = codetri & 15;
            let c = if fec < fecmax {
                let cf = vertex_fifo[vertex_off.wrapping_sub(1).wrapping_sub(fec as usize) & 15];
                let fec0 = fec == 0;
                let cv = if fec0 { next } else { cf };
                if fec0 {
                    next = next.wrapping_add(1);
                }
                push_vertex_fifo(&mut vertex_fifo, cv, &mut vertex_off, fec0);
                cv
            } else {
                ensure!(data_pos <= data_safe_end, "meshopt index data overflow");
                let cv = if fec != 15 {
                    last.wrapping_add((fec as i32 * 2 - 27) as u32)
                } else {
                    decode_index_delta(encoded, &mut data_pos, last)?
                };
                last = cv;
                push_vertex_fifo(&mut vertex_fifo, cv, &mut vertex_off, true);
                cv
            };
            push_edge_fifo(&mut edge_fifo, c, b, &mut edge_off);
            push_edge_fifo(&mut edge_fifo, a, c, &mut edge_off);
            write_index(&mut out, index_size, a);
            write_index(&mut out, index_size, b);
            write_index(&mut out, index_size, c);
        } else if codetri < 0xfe {
            let codeaux = codeaux_table[(codetri & 15) as usize];
            let feb = (codeaux >> 4) as usize;
            let fec = (codeaux & 15) as usize;
            let a = next;
            next = next.wrapping_add(1);
            let feb0 = feb == 0;
            let b = if feb0 { next } else { vertex_fifo[vertex_off.wrapping_sub(feb) & 15] };
            if feb0 {
                next = next.wrapping_add(1);
            }
            let fec0 = fec == 0;
            let c = if fec0 { next } else { vertex_fifo[vertex_off.wrapping_sub(fec) & 15] };
            if fec0 {
                next = next.wrapping_add(1);
            }
            write_index(&mut out, index_size, a);
            write_index(&mut out, index_size, b);
            write_index(&mut out, index_size, c);
            push_vertex_fifo(&mut vertex_fifo, a, &mut vertex_off, true);
            push_vertex_fifo(&mut vertex_fifo, b, &mut vertex_off, feb0);
            push_vertex_fifo(&mut vertex_fifo, c, &mut vertex_off, fec0);
            push_edge_fifo(&mut edge_fifo, b, a, &mut edge_off);
            push_edge_fifo(&mut edge_fifo, c, b, &mut edge_off);
            push_edge_fifo(&mut edge_fifo, a, c, &mut edge_off);
        } else {
            ensure!(data_pos < data_safe_end, "meshopt slow-path codeaux truncated");
            let codeaux = encoded[data_pos];
            data_pos += 1;
            let fea = if codetri == 0xfe { 0usize } else { 15usize };
            let feb = (codeaux >> 4) as usize;
            let fec = (codeaux & 15) as usize;
            if codeaux == 0 {
                next = 0;
            }
            let mut a = if fea == 0 {
                let v = next;
                next = next.wrapping_add(1);
                v
            } else {
                0
            };
            let mut b = if feb == 0 {
                let v = next;
                next = next.wrapping_add(1);
                v
            } else {
                vertex_fifo[vertex_off.wrapping_sub(feb) & 15]
            };
            let mut c = if fec == 0 {
                let v = next;
                next = next.wrapping_add(1);
                v
            } else {
                vertex_fifo[vertex_off.wrapping_sub(fec) & 15]
            };
            if fea == 15 {
                a = decode_index_delta(encoded, &mut data_pos, last)?;
                last = a;
            }
            if feb == 15 {
                b = decode_index_delta(encoded, &mut data_pos, last)?;
                last = b;
            }
            if fec == 15 {
                c = decode_index_delta(encoded, &mut data_pos, last)?;
                last = c;
            }
            write_index(&mut out, index_size, a);
            write_index(&mut out, index_size, b);
            write_index(&mut out, index_size, c);
            push_vertex_fifo(&mut vertex_fifo, a, &mut vertex_off, true);
            push_vertex_fifo(&mut vertex_fifo, b, &mut vertex_off, feb == 0 || feb == 15);
            push_vertex_fifo(&mut vertex_fifo, c, &mut vertex_off, fec == 0 || fec == 15);
            push_edge_fifo(&mut edge_fifo, b, a, &mut edge_off);
            push_edge_fifo(&mut edge_fifo, c, b, &mut edge_off);
            push_edge_fifo(&mut edge_fifo, a, c, &mut edge_off);
        }
    }

    ensure!(data_pos == data_safe_end, "meshopt index trailing bytes mismatch");
    Ok(out)
}

fn decode_index_sequence(index_count: usize, index_size: usize, encoded: &[u8]) -> Result<Vec<u8>> {
    ensure!(index_size == 2 || index_size == 4, "meshopt invalid sequence index size");
    ensure!(encoded.len() >= 1 + index_count + 4, "meshopt index sequence truncated");
    ensure!((encoded[0] & 0xf0) == SEQUENCE_HEADER, "meshopt bad sequence header");
    ensure!((encoded[0] & 0x0f) <= 1, "meshopt unsupported sequence version");

    let data_safe_end = encoded.len() - 4;
    let mut pos = 1usize;
    let mut last = [0u32; 2];
    let mut out = Vec::with_capacity(index_count * index_size);

    for _ in 0..index_count {
        ensure!(pos < data_safe_end, "meshopt index sequence overflow");
        let mut v = decode_vbyte(encoded, &mut pos)?;
        let current = (v & 1) as usize;
        v >>= 1;
        let d = (v >> 1) ^ 0u32.wrapping_sub(v & 1);
        let idx = last[current].wrapping_add(d);
        last[current] = idx;
        write_index(&mut out, index_size, idx);
    }

    ensure!(pos == data_safe_end, "meshopt index sequence trailing bytes mismatch");
    Ok(out)
}

fn apply_filter(data: &mut [u8], count: usize, stride: usize, filter: &str) -> Result<()> {
    match filter {
        "" | "NONE" => Ok(()),
        "EXPONENTIAL" => {
            ensure!(stride.is_multiple_of(4), "meshopt exp filter stride");
            for chunk in data.chunks_exact_mut(4) {
                let v = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                let m = ((v << 8) as i32) >> 8;
                let e = (v as i32) >> 24;
                let scale = f32::from_bits(((e + 127) as u32) << 23);
                let f = scale * (m as f32);
                chunk.copy_from_slice(&f.to_bits().to_le_bytes());
            }
            Ok(())
        }
        "OCTAHEDRAL" => {
            if stride == 4 {
                for i in 0..count {
                    let b = &mut data[i * 4..i * 4 + 4];
                    let mut x = (b[0] as i8) as f32;
                    let mut y = (b[1] as i8) as f32;
                    let z = (b[2] as i8) as f32 - x.abs() - y.abs();
                    let t = z.min(0.);
                    x += if x >= 0. { t } else { -t };
                    y += if y >= 0. { t } else { -t };
                    let l = (x * x + y * y + z * z).sqrt().max(1e-8);
                    let s = 127.0 / l;
                    b[0] = (x * s + if x >= 0. { 0.5 } else { -0.5 }) as i32 as i8 as u8;
                    b[1] = (y * s + if y >= 0. { 0.5 } else { -0.5 }) as i32 as i8 as u8;
                    b[2] = (z * s + if z >= 0. { 0.5 } else { -0.5 }) as i32 as i8 as u8;
                }
            } else if stride == 8 {
                for i in 0..count {
                    let b = &mut data[i * 8..i * 8 + 8];
                    let mut x = i16::from_le_bytes([b[0], b[1]]) as f32;
                    let mut y = i16::from_le_bytes([b[2], b[3]]) as f32;
                    let z = i16::from_le_bytes([b[4], b[5]]) as f32 - x.abs() - y.abs();
                    let t = z.min(0.);
                    x += if x >= 0. { t } else { -t };
                    y += if y >= 0. { t } else { -t };
                    let l = (x * x + y * y + z * z).sqrt().max(1e-8);
                    let s = 32767.0 / l;
                    let xf = (x * s + if x >= 0. { 0.5 } else { -0.5 }) as i32 as i16;
                    let yf = (y * s + if y >= 0. { 0.5 } else { -0.5 }) as i32 as i16;
                    let zf = (z * s + if z >= 0. { 0.5 } else { -0.5 }) as i32 as i16;
                    b[0..2].copy_from_slice(&xf.to_le_bytes());
                    b[2..4].copy_from_slice(&yf.to_le_bytes());
                    b[4..6].copy_from_slice(&zf.to_le_bytes());
                }
            } else {
                bail!("meshopt oct filter invalid stride {stride}");
            }
            Ok(())
        }
        "QUATERNION" => {
            ensure!(stride == 8, "meshopt quat filter invalid stride {stride}");
            let scale = 32767.0_f32 / std::f32::consts::SQRT_2;
            for i in 0..count {
                let b = &mut data[i * 8..i * 8 + 8];
                let d0 = i16::from_le_bytes([b[0], b[1]]);
                let d1 = i16::from_le_bytes([b[2], b[3]]);
                let d2 = i16::from_le_bytes([b[4], b[5]]);
                let d3 = i16::from_le_bytes([b[6], b[7]]);
                let sf = (d3 as i32) | 3;
                let s = sf as f32;
                let (x, y, z) = (d0 as f32, d1 as f32, d2 as f32);
                let ww = (s * s * 2.0 - x * x - y * y - z * z).max(0.0);
                let w = ww.sqrt();
                let ss = scale / s;
                let xf = (x * ss + if x >= 0. { 0.5 } else { -0.5 }) as i32 as i16;
                let yf = (y * ss + if y >= 0. { 0.5 } else { -0.5 }) as i32 as i16;
                let zf = (z * ss + if z >= 0. { 0.5 } else { -0.5 }) as i32 as i16;
                let wf = (w * ss + 0.5) as i32 as i16;
                let qc = (d3 & 3) as usize;
                let mut out = [0i16; 4];
                out[(qc + 1) & 3] = xf;
                out[(qc + 2) & 3] = yf;
                out[(qc + 3) & 3] = zf;
                out[qc & 3] = wf;
                for (c, val) in out.into_iter().enumerate() {
                    b[c * 2..c * 2 + 2].copy_from_slice(&val.to_le_bytes());
                }
            }
            Ok(())
        }
        "COLOR" => {
            if stride == 4 {
                for i in 0..count {
                    let b = &mut data[i * 4..i * 4 + 4];
                    let mut a_scale = b[3] as i32;
                    a_scale |= a_scale >> 1;
                    a_scale |= a_scale >> 2;
                    a_scale |= a_scale >> 4;
                    let y = b[0] as i32;
                    let co = (b[1] as i8) as i32;
                    let cg = (b[2] as i8) as i32;
                    let r = y + co - cg;
                    let g = y + cg;
                    let bl = y - co - cg;
                    let a = (((b[3] as i32) << 1) & a_scale) | ((b[3] as i32) & 1);
                    let ss = if a_scale > 0 { 255.0 / a_scale as f32 } else { 0.0 };
                    b[0] = (r as f32 * ss + 0.5).clamp(0., 255.) as u8;
                    b[1] = (g as f32 * ss + 0.5).clamp(0., 255.) as u8;
                    b[2] = (bl as f32 * ss + 0.5).clamp(0., 255.) as u8;
                    b[3] = (a as f32 * ss + 0.5).clamp(0., 255.) as u8;
                }
            } else if stride == 8 {
                for i in 0..count {
                    let b = &mut data[i * 8..i * 8 + 8];
                    let y = u16::from_le_bytes([b[0], b[1]]) as i32;
                    let co = i16::from_le_bytes([b[2], b[3]]) as i32;
                    let cg = i16::from_le_bytes([b[4], b[5]]) as i32;
                    let raw_a = u16::from_le_bytes([b[6], b[7]]) as i32;
                    let mut a_scale = raw_a;
                    a_scale |= a_scale >> 1;
                    a_scale |= a_scale >> 2;
                    a_scale |= a_scale >> 4;
                    a_scale |= a_scale >> 8;
                    let r = y + co - cg;
                    let g = y + cg;
                    let bl = y - co - cg;
                    let a = ((raw_a << 1) & a_scale) | (raw_a & 1);
                    let ss = if a_scale > 0 { 65535.0 / a_scale as f32 } else { 0.0 };
                    let vals = [r, g, bl, a].map(|v| (v as f32 * ss + 0.5).clamp(0., 65535.) as u16);
                    for (c, val) in vals.into_iter().enumerate() {
                        b[c * 2..c * 2 + 2].copy_from_slice(&val.to_le_bytes());
                    }
                }
            } else {
                bail!("meshopt color filter invalid stride {stride}");
            }
            Ok(())
        }
        other => bail!("meshopt unsupported filter {other}"),
    }
}

fn read_component_f32(slice: &[u8], comp_type: u64, normalized: bool) -> Result<f32> {
    Ok(match comp_type {
        5126 => f32::from_le_bytes(slice[0..4].try_into()?),
        5120 => {
            let v = slice[0] as i8 as f32;
            if normalized { (v / 127.0).max(-1.0) } else { v }
        }
        5121 => {
            let v = slice[0] as f32;
            if normalized { v / 255.0 } else { v }
        }
        5122 => {
            let v = i16::from_le_bytes(slice[0..2].try_into()?) as f32;
            if normalized { (v / 32767.0).max(-1.0) } else { v }
        }
        5123 => {
            let v = u16::from_le_bytes(slice[0..2].try_into()?) as f32;
            if normalized { v / 65535.0 } else { v }
        }
        other => bail!("unsupported quantized componentType {other}"),
    })
}

fn comp_byte_size(comp_type: u64) -> Result<usize> {
    Ok(match comp_type {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        other => bail!("unsupported glTF componentType {other}"),
    })
}

fn pad4(v: &mut Vec<u8>, byte: u8) {
    while !v.len().is_multiple_of(4) {
        v.push(byte);
    }
}

fn split_gltf_raw(bytes: &[u8]) -> Result<(Value, Option<&[u8]>)> {
    if bytes.len() >= 20 && &bytes[0..4] == b"glTF" {
        let mut pos = 12usize;
        let mut json_val = None;
        let mut bin_slice = None;
        while pos + 8 <= bytes.len() {
            let chunk_len = u32::from_le_bytes(bytes[pos..pos + 4].try_into()?) as usize;
            let chunk_type = &bytes[pos + 4..pos + 8];
            pos += 8;
            ensure!(pos + chunk_len <= bytes.len(), "truncated GLB chunk");
            let chunk = &bytes[pos..pos + chunk_len];
            if chunk_type == b"JSON" {
                json_val = Some(serde_json::from_slice::<Value>(chunk)?);
            } else if chunk_type == b"BIN\0" {
                bin_slice = Some(chunk);
            }
            pos += chunk_len;
        }
        let doc = json_val.context("GLB missing JSON chunk")?;
        return Ok((doc, bin_slice));
    }
    Ok((serde_json::from_slice::<Value>(bytes)?, None))
}

fn pack_glb(doc: &Value, bin: &[u8]) -> Result<Vec<u8>> {
    let mut json_bytes = serde_json::to_vec(doc)?;
    pad4(&mut json_bytes, b' ');
    let bin_pad = (4 - (bin.len() % 4)) % 4;
    let total = 12 + 8 + json_bytes.len() + 8 + bin.len() + bin_pad;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&((bin.len() + bin_pad) as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(bin);
    out.resize(out.len() + bin_pad, 0);
    Ok(out)
}

fn has_extension(doc: &Value, ext_name: &str) -> bool {
    for key in ["extensionsUsed", "extensionsRequired"] {
        if doc
            .get(key)
            .and_then(Value::as_array)
            .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(ext_name)))
        {
            return true;
        }
    }
    false
}

/// If `bytes` uses `EXT_meshopt_compression` or `KHR_mesh_quantization`, decode
/// all compressed buffer views and dequantize vertex attributes into a clean,
/// single-buffer uncompressed GLB 2.0. Otherwise return `bytes` untouched.
pub fn normalize_glb<'a>(bytes: &'a [u8]) -> Result<Cow<'a, [u8]>> {
    let Ok((mut doc, bin_chunk)) = split_gltf_raw(bytes) else {
        return Ok(Cow::Borrowed(bytes));
    };
    let uses_meshopt = has_extension(&doc, "EXT_meshopt_compression")
        || doc.get("bufferViews").and_then(Value::as_array).is_some_and(|bvs| {
            bvs.iter()
                .any(|bv| bv.get("extensions").and_then(|e| e.get("EXT_meshopt_compression")).is_some())
        });
    let uses_quant = has_extension(&doc, "KHR_mesh_quantization");
    if !uses_meshopt && !uses_quant {
        return Ok(Cow::Borrowed(bytes));
    }

    // Load concrete source buffers (skipping meshopt virtual fallback buffers).
    let mut src_buffers: Vec<Option<Cow<'a, [u8]>>> = Vec::new();
    let mut used_bin = false;
    if let Some(bufs) = doc.get("buffers").and_then(Value::as_array) {
        for buf in bufs {
            let is_fallback = buf
                .get("extensions")
                .and_then(|e| e.get("EXT_meshopt_compression"))
                .and_then(|m| m.get("fallback"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            if let Some(uri) = buf.get("uri").and_then(Value::as_str) {
                let (_, content) = uri
                    .strip_prefix("data:")
                    .and_then(|s| s.split_once(','))
                    .context("unsupported external buffer URI")?;
                src_buffers.push(Some(Cow::Owned(STANDARD.decode(content)?)));
            } else if is_fallback {
                src_buffers.push(None);
            } else if !used_bin && let Some(b) = bin_chunk {
                used_bin = true;
                src_buffers.push(Some(Cow::Borrowed(b)));
            } else {
                src_buffers.push(None);
            }
        }
    }

    let mut out_bin = Vec::<u8>::with_capacity(bytes.len().saturating_mul(2));
    if let Some(bvs) = doc.get_mut("bufferViews").and_then(Value::as_array_mut) {
        for bv in bvs.iter_mut() {
            pad4(&mut out_bin, 0);
            let new_off = out_bin.len();
            if let Some(ext) = bv.get("extensions").and_then(|e| e.get("EXT_meshopt_compression")).cloned()
            {
                let src_idx = ext.get("buffer").and_then(Value::as_u64).unwrap_or(0) as usize;
                let src_off = ext.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let src_len =
                    ext.get("byteLength").and_then(Value::as_u64).context("meshopt missing byteLength")?
                        as usize;
                let count =
                    ext.get("count").and_then(Value::as_u64).context("meshopt missing count")? as usize;
                let stride =
                    ext.get("byteStride").and_then(Value::as_u64).context("meshopt missing byteStride")?
                        as usize;
                let mode = ext.get("mode").and_then(Value::as_str).context("meshopt missing mode")?;
                let filter = ext.get("filter").and_then(Value::as_str).unwrap_or("NONE");

                let src = src_buffers
                    .get(src_idx)
                    .and_then(Option::as_deref)
                    .context("meshopt source buffer missing")?;
                let encoded = src
                    .get(src_off..src_off.checked_add(src_len).context("meshopt offset overflow")?)
                    .context("meshopt slice out of bounds")?;

                let mut decoded = match mode {
                    "ATTRIBUTES" => decode_vertex_buffer(count, stride, encoded)?,
                    "TRIANGLES" => decode_index_buffer(count, stride, encoded)?,
                    "INDICES" => decode_index_sequence(count, stride, encoded)?,
                    other => bail!("meshopt unsupported mode {other}"),
                };
                if mode == "ATTRIBUTES" {
                    apply_filter(&mut decoded, count, stride, filter)?;
                }

                let decoded_len = decoded.len();
                out_bin.extend_from_slice(&decoded);
                if let Some(obj) = bv.as_object_mut() {
                    obj.insert("buffer".into(), json!(0));
                    obj.insert("byteOffset".into(), json!(new_off));
                    obj.insert("byteLength".into(), json!(decoded_len));
                    if let Some(exts) = obj.get_mut("extensions").and_then(Value::as_object_mut) {
                        exts.remove("EXT_meshopt_compression");
                        if exts.is_empty() {
                            obj.remove("extensions");
                        }
                    }
                }
            } else {
                let src_idx = bv.get("buffer").and_then(Value::as_u64).unwrap_or(0) as usize;
                let src_off = bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let src_len =
                    bv.get("byteLength").and_then(Value::as_u64).context("bufferView missing byteLength")?
                        as usize;
                let src = src_buffers
                    .get(src_idx)
                    .and_then(Option::as_deref)
                    .context("bufferView source buffer missing")?;
                let raw = src
                    .get(src_off..src_off.checked_add(src_len).context("bufferView offset overflow")?)
                    .context("bufferView slice out of bounds")?;
                out_bin.extend_from_slice(raw);
                if let Some(obj) = bv.as_object_mut() {
                    obj.insert("buffer".into(), json!(0));
                    obj.insert("byteOffset".into(), json!(new_off));
                }
            }
        }
    }

    // Collect vertex attributes that need float dequantization (e.g. I8/I16 NORMAL or POSITION).
    let mut dequant_targets = std::collections::BTreeMap::<usize, (usize, bool)>::new();
    if let Some(meshes) = doc.get("meshes").and_then(Value::as_array) {
        for mesh in meshes {
            if let Some(prims) = mesh.get("primitives").and_then(Value::as_array) {
                for prim in prims {
                    if let Some(attrs) = prim.get("attributes").and_then(Value::as_object) {
                        for (sem, acc_val) in attrs {
                            let Some(acc_idx) = acc_val.as_u64().map(|v| v as usize) else {
                                continue;
                            };
                            let Some(acc) =
                                doc.get("accessors").and_then(Value::as_array).and_then(|a| a.get(acc_idx))
                            else {
                                continue;
                            };
                            let comp = acc.get("componentType").and_then(Value::as_u64).unwrap_or(5126);
                            let ty = acc.get("type").and_then(Value::as_str).unwrap_or("");
                            if (sem == "NORMAL" || sem == "POSITION") && ty == "VEC3" && comp != 5126 {
                                dequant_targets.insert(acc_idx, (3, sem == "NORMAL"));
                            } else if sem.starts_with("TEXCOORD_")
                                && ty == "VEC2"
                                && matches!(comp, 5120 | 5122)
                            {
                                dequant_targets.insert(acc_idx, (2, false));
                            }
                        }
                    }
                }
            }
        }
    }

    for (acc_idx, (dims, renormalize)) in dequant_targets {
        let Some(acc) = doc.get("accessors").and_then(Value::as_array).and_then(|a| a.get(acc_idx)) else {
            continue;
        };
        let Some(bv_idx) = acc.get("bufferView").and_then(Value::as_u64).map(|v| v as usize) else {
            continue;
        };
        let acc_off = acc.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let count = acc.get("count").and_then(Value::as_u64).unwrap_or(0) as usize;
        let comp = acc.get("componentType").and_then(Value::as_u64).unwrap_or(5126);
        let normalized = acc.get("normalized").and_then(Value::as_bool).unwrap_or(false);
        let Some(bv) = doc.get("bufferViews").and_then(Value::as_array).and_then(|v| v.get(bv_idx)) else {
            continue;
        };
        let bv_off = bv.get("byteOffset").and_then(Value::as_u64).unwrap_or(0) as usize;
        let csize = comp_byte_size(comp)?;
        let elem_size = csize * dims;
        let stride = bv.get("byteStride").and_then(Value::as_u64).map(|v| v as usize).unwrap_or(elem_size);

        pad4(&mut out_bin, 0);
        let new_bv_off = out_bin.len();
        let mut floats = Vec::<u8>::with_capacity(count * dims * 4);
        for i in 0..count {
            let base = bv_off + acc_off + i * stride;
            let mut vals = [0.0f32; 3];
            for (d, slot) in vals.iter_mut().take(dims).enumerate() {
                let s = out_bin
                    .get(base + d * csize..base + (d + 1) * csize)
                    .context("quantized attribute out of bounds")?;
                *slot = read_component_f32(s, comp, normalized)?;
            }
            if renormalize && dims == 3 {
                let len = (vals[0] * vals[0] + vals[1] * vals[1] + vals[2] * vals[2]).sqrt();
                if len > 1e-6 {
                    vals[0] /= len;
                    vals[1] /= len;
                    vals[2] /= len;
                } else {
                    vals = [0., 1., 0.];
                }
            }
            for &f in vals.iter().take(dims) {
                floats.extend_from_slice(&f.to_le_bytes());
            }
        }
        let new_bv_len = floats.len();
        out_bin.extend_from_slice(&floats);

        let new_bv_idx = {
            let bvs =
                doc.get_mut("bufferViews").and_then(Value::as_array_mut).context("missing bufferViews")?;
            let idx = bvs.len();
            bvs.push(json!({
                "buffer": 0,
                "byteOffset": new_bv_off,
                "byteLength": new_bv_len,
                "target": 34962
            }));
            idx
        };
        if let Some(acc_obj) = doc
            .get_mut("accessors")
            .and_then(Value::as_array_mut)
            .and_then(|a| a.get_mut(acc_idx))
            .and_then(Value::as_object_mut)
        {
            acc_obj.insert("bufferView".into(), json!(new_bv_idx));
            acc_obj.insert("byteOffset".into(), json!(0));
            acc_obj.insert("componentType".into(), json!(5126));
            acc_obj.remove("normalized");
        }
    }

    pad4(&mut out_bin, 0);
    if let Some(root) = doc.as_object_mut() {
        root.insert("buffers".into(), json!([{ "byteLength": out_bin.len() }]));
        for key in ["extensionsUsed", "extensionsRequired"] {
            if let Some(arr) = root.get_mut(key).and_then(Value::as_array_mut) {
                arr.retain(|v| {
                    !matches!(v.as_str(), Some("EXT_meshopt_compression" | "KHR_mesh_quantization"))
                });
                if arr.is_empty() {
                    root.remove(key);
                }
            }
        }
    }

    Ok(Cow::Owned(pack_glb(&doc, &out_bin)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passthrough_plain_gltf_without_meshopt_or_quantization() -> Result<()> {
        let plain = br#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[]}],"nodes":[]}"#;
        let out = normalize_glb(plain)?;
        assert!(matches!(out, Cow::Borrowed(_)));
        assert_eq!(out.as_ref(), plain);
        Ok(())
    }

    #[test]
    fn dequantizes_i8_normalized_normals_to_unit_f32() -> Result<()> {
        // Minimal GLB with 3 vertices (F32 positions + KHR_mesh_quantization I8 normalized normals)
        let mut bin = Vec::new();
        for p in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            for f in p {
                bin.extend_from_slice(&f.to_le_bytes());
            }
        }
        // 3 quantized I8 normalized normals padded to 4-byte stride: (0, 0, 127) -> (0, 0, 1)
        for _ in 0..3 {
            bin.extend_from_slice(&[0u8, 0u8, 127u8, 0u8]);
        }
        let doc = json!({
            "asset": { "version": "2.0" },
            "extensionsUsed": ["KHR_mesh_quantization"],
            "extensionsRequired": ["KHR_mesh_quantization"],
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36, "target": 34962 },
                { "buffer": 0, "byteOffset": 36, "byteLength": 12, "byteStride": 4, "target": 34962 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0] },
                { "bufferView": 1, "componentType": 5120, "count": 3, "type": "VEC3", "normalized": true }
            ],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "NORMAL": 1 } }] }],
            "nodes": [{ "mesh": 0 }],
            "scenes": [{ "nodes": [0] }],
            "scene": 0
        });
        let glb = pack_glb(&doc, &bin)?;
        let normalized = normalize_glb(&glb)?;
        assert!(matches!(normalized, Cow::Owned(_)));
        let imported = crate::imported::load(normalized.as_ref())?;
        assert_eq!(imported.triangles, 1);
        let n = imported.pieces[0].mesh.normals().expect("normals preserved")[0];
        assert!((n[2] - 1.0).abs() < 1e-4, "expected unit +Z normal, got {n:?}");
        Ok(())
    }

    #[test]
    fn exponential_filter_decodes_known_float_bits() -> Result<()> {
        // mantissa = 1, exponent = 0 -> 1.0 * 2^0 = 1.0f32
        // mantissa = -3, exponent = 2 -> -3.0 * 2^2 = -12.0f32
        let e0: u32 = 1u32;
        let e1: u32 = (2u32 << 24) | ((-3i32 as u32) & 0x00ff_ffff);
        let mut buf = Vec::new();
        buf.extend_from_slice(&e0.to_le_bytes());
        buf.extend_from_slice(&e1.to_le_bytes());
        apply_filter(&mut buf, 1, 8, "EXPONENTIAL")?;
        let f0 = f32::from_le_bytes(buf[0..4].try_into()?);
        let f1 = f32::from_le_bytes(buf[4..8].try_into()?);
        assert!((f0 - 1.0).abs() < 1e-6);
        assert!((f1 + 12.0).abs() < 1e-6);
        Ok(())
    }
}
