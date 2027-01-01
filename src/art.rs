use crate::library::{Entry, Library};
use anyhow::Result;
use jian_ui::{LayoutId, Painter, prelude::*, scene3d::Scene3d};
use op_editor_core::model3d::Model3d;

use std::{cell::RefCell, sync::Arc};

const MAX_CACHED_IMAGE_BYTES: usize = 64 * 1024 * 1024;
const MAX_CACHED_IMAGES: usize = 24;

struct DecodedEntry {
    key: (u64, usize),
    frame: jian_widgets::VideoFrame,
    used: u64,
}

struct ImageCache {
    entries: Vec<DecodedEntry>,
    bytes: usize,
    tick: u64,
}

impl ImageCache {
    const fn new() -> Self {
        Self { entries: Vec::new(), bytes: 0, tick: 0 }
    }

    fn get_or_decode(&mut self, id: u64, encoded: &[u8]) -> Option<jian_widgets::VideoFrame> {
        if encoded.is_empty() {
            return None;
        }
        let key = (id, encoded.len());
        self.tick = self.tick.wrapping_add(1);
        let tick = self.tick;
        if let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) {
            entry.used = tick;
            return Some(entry.frame.clone());
        }
        let mut reader =
            image::ImageReader::new(std::io::Cursor::new(encoded)).with_guessed_format().ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let rgba = reader.decode().ok()?.into_rgba8();
        let (width, height) = rgba.dimensions();
        let raw: Arc<[u8]> = Arc::from(rgba.into_raw());
        let size = raw.len();
        if size == 0 || size > MAX_CACHED_IMAGE_BYTES {
            return None;
        }
        let frame = jian_widgets::VideoFrame {
            width,
            height,
            id: id ^ (encoded.len() as u64).rotate_left(32),
            rgba: raw,
        };
        while (self.bytes + size > MAX_CACHED_IMAGE_BYTES || self.entries.len() >= MAX_CACHED_IMAGES)
            && !self.entries.is_empty()
        {
            if let Some((idx, _)) = self.entries.iter().enumerate().min_by_key(|(_, e)| e.used) {
                let removed = self.entries.swap_remove(idx);
                self.bytes = self.bytes.saturating_sub(removed.frame.rgba.len());
            } else {
                break;
            }
        }
        self.bytes += size;
        self.entries.push(DecodedEntry { key, frame: frame.clone(), used: tick });
        Some(frame)
    }
}

/// Draw a cached image without copying its encoded PNG/JPEG bytes on every frame.
/// Falls back to [`Painter::draw_image`] when decoding fails or a custom painter
/// does not support [`Painter::draw_video_frame`].
pub(crate) fn draw_cached_image(p: &mut dyn Painter, rect: Rect, id: u64, encoded: &[u8]) {
    thread_local! {
        static CACHE: RefCell<ImageCache> = const { RefCell::new(ImageCache::new()) };
    }
    let frame = CACHE.with_borrow_mut(|cache| cache.get_or_decode(id, encoded));
    if let Some(frame) = frame {
        let placement = jian_widgets::VideoFramePlacement {
            rect,
            mode: jian_widgets::ImageDrawMode::Fill,
            adjustments: jian_widgets::ImageAdjustments::default(),
            opacity: 1.0,
            corner_radius: 0.0,
            transform: None,
            blend_mode: jian_widgets::ImageBlendMode::Normal,
            tile_scale: 1.0,
        };
        if p.draw_video_frame(id, &frame, placement) {
            return;
        }
    }
    p.draw_image(rect, id, encoded);
}

pub fn c(x: u32) -> Color {
    Color::rgb_u8((x >> 16) as u8, (x >> 8) as u8, x as u8)
}
#[derive(Clone)]
pub enum Media {
    Model(Arc<Model3d>),
    Imported(Arc<crate::imported::Imported>),
    Photo(Arc<Vec<u8>>, u64, f32),
}
impl Media {
    pub fn load(lib: &Library, e: &Entry) -> Result<Self> {
        if e.image {
            let bytes = std::fs::read(lib.path(&e.file)?)?;
            let image = jian_ui::scene3d::decode_texture(&bytes).map_err(anyhow::Error::msg)?;
            let [w, h] = image.size();
            // File timestamps are not texture identities. Several imported images
            // can be written in one tick on the same filesystem.
            use std::hash::{DefaultHasher, Hasher};
            let mut key = DefaultHasher::new();
            key.write(&bytes);
            Ok(Self::Photo(Arc::new(bytes), key.finish(), w as f32 / h as f32))
        } else {
            if crate::imported::external(&e.file) {
                return Ok(Self::Imported(Arc::new(crate::imported::load(&std::fs::read(
                    lib.path(&e.file)?,
                )?)?)));
            }
            Ok(Self::Model(Arc::new(lib.model(&e.file)?)))
        }
    }
}
#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self { yaw: 28., pitch: 12., zoom: 1. }
    }
}

pub fn scene(model: &Model3d, cam: Camera, aspect: f32) -> Arc<Scene3d> {
    let mut m = model.clone();
    m.spin = false;
    m.shadows = false;
    m.yaw = cam.yaw;
    m.pitch = cam.pitch;
    m.zoom = cam.zoom * 0.769;
    Arc::new(op_editor_ui::widgets::model3d::render_scene(&m, aspect, 0.))
}
pub struct Brand;
impl IntoElement for Brand {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Brand {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&ElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let size = taffy::Dimension::Length(36.);
        (
            window.request_layout(
                taffy::Style { size: taffy::Size { width: size, height: size }, ..Default::default() },
                &[],
            ),
            (),
        )
    }
    fn prepaint(&mut self, _: Option<&ElementId>, _: Rect, _: &mut (), _: &mut Window, _: &mut App) {}
    fn paint(
        &mut self,
        _: Option<&ElementId>,
        r: Rect,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
        p: &mut dyn Painter,
    ) {
        draw_cached_image(p, r, 0xfe7721, include_bytes!("../assets/nova-mark-64.png"));
    }
}
pub struct Art {
    pub media: Option<Media>,
    pub camera: Camera,
    pub main: bool,
}
impl IntoElement for Art {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}
impl Element for Art {
    type RequestLayoutState = ();
    type PrepaintState = ();
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&ElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let full = taffy::Dimension::Percent(1.);
        (
            window.request_layout(
                taffy::Style { size: taffy::Size { width: full, height: full }, ..Default::default() },
                &[],
            ),
            (),
        )
    }
    fn prepaint(&mut self, _: Option<&ElementId>, _: Rect, _: &mut (), _: &mut Window, _: &mut App) {}
    fn paint(
        &mut self,
        _: Option<&ElementId>,
        r: Rect,
        _: &mut (),
        _: &mut (),
        _: &mut Window,
        _: &mut App,
        p: &mut dyn Painter,
    ) {
        if r.size.min_element() <= 0. {
            return;
        }
        p.save();
        p.clip_round_rect(r, if self.main { 0. } else { 7. });
        let (w, h) = (r.size.x, r.size.y);
        if !self.main {
            p.fill_round_rect_radial_gradient(
                r,
                0.,
                &[(0., c(0x575a7b)), (0.58, c(0x34364e)), (1., c(0x1c1e2c))],
                0.5,
                0.58,
                0.76,
                1.,
            );
        }
        match &self.media {
            Some(Media::Photo(img, key, ratio)) => {
                let scale =
                    if self.main { (w / ratio).min(h) * self.camera.zoom } else { (w / ratio).max(h) };
                let size = Point2D::new(*ratio * scale, scale);
                draw_cached_image(p, Rect { origin: r.origin + (r.size - size) * 0.5, size }, *key, img);
            }
            Some(Media::Model(m)) => {
                p.draw_scene_3d(r, scene(m, self.camera, w / h));
            }
            Some(Media::Imported(m)) => {
                let mut snapshot = scene(&Model3d::default(), self.camera, w / h);
                let scene = Arc::make_mut(&mut snapshot);
                scene.objects = m.pieces.clone();
                scene.softbox = true;
                scene.camera.near = 0.45;
                p.draw_scene_3d(r, snapshot);
            }
            None => {}
        }
        p.restore();
    }
}
