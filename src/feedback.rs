//! Optional, bounded game-canvas evidence from a phone playtest. Store
//! validated JPEGs only. A player never supplies paths, URLs or executable code.
use crate::i18n::tr;
use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
    time::Instant,
};

pub const MAX_BYTES: usize = 3 * 1024 * 1024;
const MAX_JPEG: usize = 44 * 1024;
const MAX_FRAMES: usize = 50;
const MAX_MS: u32 = 6000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Note {
    pub text: String,
    pub clip: Option<Arc<Clip>>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub size: (u32, u32),
    pub ms: u32,
    pub bytes: Arc<Vec<u8>>,
    pub key: u64,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Clip {
    pub portrait: bool,
    pub frames: Vec<Frame>,
    pub mark: Option<Mark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub frame: usize,
    // Coordinates are in thousandths of the logical game area.
    pub x: u16,
    pub y: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attachment {
    text: String,
    frames: Vec<(u32, String)>,
    mark: Option<Mark>,
}
fn clean(text: &str) -> Result<String> {
    ensure!(text.len() <= 1024, "Feedback too long");
    let note = text.split_whitespace().collect::<Vec<_>>().join(" ");
    ensure!(
        !note.is_empty()
            && note.chars().count() <= 180
            && !note
                .chars()
                .any(|c| { c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}') }),
        "Invalid feedback"
    );
    Ok(note)
}
impl Note {
    pub fn plain(body: &[u8]) -> Result<Self> {
        Ok(Self { text: clean(std::str::from_utf8(body)?)?, clip: None })
    }
    pub fn with_clip(body: &[u8], portrait: bool) -> Result<Self> {
        ensure!(body.len() <= MAX_BYTES, "Attachment too large");
        let value: Attachment = serde_json::from_slice(body)?;
        let text = clean(&value.text)?;
        ensure!((1..=MAX_FRAMES).contains(&value.frames.len()), "Invalid frame count");
        if let Some(mark) = value.mark {
            ensure!(mark.frame < value.frames.len() && mark.x <= 1000 && mark.y <= 1000, "Invalid marker");
        }
        let size = if portrait { (270, 480) } else { (480, 270) };
        let single = value.frames.len() == 1;
        let limit = if single { 160 * 1024 } else { MAX_JPEG };
        let mut frames = Vec::<Frame>::with_capacity(value.frames.len());
        for (ms, data) in value.frames {
            ensure!(
                ms <= MAX_MS && frames.last().map_or(ms == 0, |last| ms > last.ms),
                "Invalid frame time"
            );
            ensure!(data.len() <= limit.div_ceil(3) * 4, "Frame too large");
            let raw = STANDARD.decode(data)?;
            ensure!(raw.len() <= limit, "Frame too large");
            // Reject unexpected dimensions before any pixel allocation.
            let reader =
                image::ImageReader::with_format(std::io::Cursor::new(&raw), image::ImageFormat::Jpeg);
            let dims = reader.into_dimensions()?;
            ensure!(dims == size || (single && dims == (size.0 * 2, size.1 * 2)), "Invalid playtest frame");
            let picture = image::load_from_memory_with_format(&raw, image::ImageFormat::Jpeg)?;
            // Normalize the image and drop all transport metadata.
            let mut bytes = Vec::new();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 87).encode_image(&picture)?;
            let mut hash = DefaultHasher::new();
            bytes.hash(&mut hash);
            frames.push(Frame { size: dims, ms, bytes: Arc::new(bytes), key: hash.finish() });
        }
        Ok(Self { text, clip: Some(Arc::new(Clip { frames, portrait, mark: value.mark })) })
    }
    pub fn request(&self) -> String {
        let Some(clip) = &self.clip else { return self.text.clone() };
        let Some(m) = clip.mark else { return self.text.clone() };
        let (w, h) = if clip.portrait { (720u32, 1280u32) } else { (1280u32, 720u32) };
        let pos = |frac: u16, span: u32| ((u32::from(frac) * span + 500) / 1000).min(span - 1);
        let at = if clip.frames.len() > 1 {
            format!(" · {:.2} s", clip.frames[m.frame].ms as f32 / 1000.)
        } else {
            String::new()
        };
        format!(
            "{}\n{} ({}, {}) · {}×{}{}",
            self.text,
            tr("标记位置", "Marked position"),
            pos(m.x, w),
            pos(m.y, h),
            w,
            h,
            at
        )
    }
}

impl Clip {
    pub fn duration(&self) -> u32 {
        self.frames.last().unwrap().ms
    }
    pub fn featured(&self) -> usize {
        self.mark.map(|p| p.frame).unwrap_or(self.frames.len() - 1)
    }
    pub fn index(&self, ms: u32) -> usize {
        self.frames.partition_point(|f| f.ms <= ms).saturating_sub(1)
    }
}

// Playback tracks the timestamps the player saw, including dropped frames.
pub struct Viewer {
    pub clip: Arc<Clip>,
    pub index: usize,
    pub slow: bool,
    pub track: Option<(f32, f32)>,
    started: Option<(Instant, u32)>,
}
impl Viewer {
    pub fn new(clip: Arc<Clip>) -> Self {
        Self { index: clip.featured(), clip, slow: false, started: None, track: None }
    }
    pub fn playing(&self) -> bool {
        self.started.is_some()
    }
    pub fn select(&mut self, i: usize) {
        self.started = None;
        self.index = i.min(self.clip.frames.len() - 1);
    }
    pub fn scrub(&mut self, x: f32) {
        if let Some((left, width)) = self.track {
            let ratio = ((x - left) / width.max(1.)).clamp(0., 1.);
            self.select(self.clip.index((ratio * self.clip.duration() as f32).round() as u32));
        }
    }
    pub fn toggle(&mut self) {
        if self.started.take().is_none() && self.clip.frames.len() > 1 {
            if self.index + 1 == self.clip.frames.len() {
                self.index = 0;
            }
            self.started = Some((Instant::now(), self.clip.frames[self.index].ms));
        }
    }
    pub fn speed(&mut self) {
        self.slow = !self.slow;
        if self.playing() {
            self.started = Some((Instant::now(), self.clip.frames[self.index].ms));
        }
    }
    pub fn tick(&mut self) -> bool {
        self.advance(Instant::now())
    }
    fn advance(&mut self, now: Instant) -> bool {
        let Some((start, from)) = self.started else { return false };
        let elapsed = now.saturating_duration_since(start).as_millis() / if self.slow { 2 } else { 1 };
        let ms = from + elapsed.min(MAX_MS as u128) as u32;
        let before = self.index;
        self.index = self.clip.index(ms);
        if ms >= self.clip.duration() {
            self.started = None;
        }
        before != self.index || !self.playing()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn timeline_honors_irregular_frames_and_pause() {
        let frames = [0, 125, 610, 700]
            .into_iter()
            .map(|ms| Frame { size: (480, 270), ms, key: 0, bytes: Default::default() })
            .collect();
        let mut v = Viewer::new(Arc::new(Clip {
            portrait: false,
            frames,
            mark: Some(Mark { frame: 1, x: 300, y: 450 }),
        }));
        assert_eq!(v.index, 1);
        v.toggle();
        let t = v.started.unwrap().0;
        v.advance(t + Duration::from_millis(484));
        assert_eq!(v.index, 1);
        v.advance(t + Duration::from_millis(485));
        assert_eq!(v.index, 2);
        v.select(0);
        assert!(!v.playing());
        v.speed();
        v.toggle();
        let t = v.started.unwrap().0;
        v.advance(t + Duration::from_millis(250));
        assert_eq!(v.index, 1);
        v.advance(t + Duration::from_secs(2));
        assert_eq!(v.index, 3);
        assert!(!v.playing());
        v.toggle();
        assert!(v.playing() && v.index == 0);
    }
}
