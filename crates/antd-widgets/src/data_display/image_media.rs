//! Safe, instance-isolated image decoding and `WidgetStore`-backed `rune::Pixels` resolution
//! for `AntImage` and `ImagePreviewGroup` (`Data Display`).

use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

use rune::Pixels;
use rune::image::{ImageLimits, SvgRasterOptions, raster_rgba_contain, svg_rgba_with_options};

use crate::context::UiCtx;

/// Explicit or encoded image source supplied to [`AntImage`](super::AntImage) or
/// [`PreviewImageItem`](super::PreviewImageItem).
#[derive(Clone, Default)]
pub enum ImageSource {
    /// No explicit decoded payload; resolve from `src` string (data URI / local file) or render fallback gradient.
    #[default]
    None,
    /// Caller-owned live GPU/CPU pixel handle passed directly to Rune without re-decoding.
    Pixels(Pixels),
    /// Borrowed static compressed bytes (e.g. `include_bytes!(...)`) in PNG, JPEG, WebP, GIF, BMP, ICO, or SVG/SVGZ.
    Static(&'static [u8]),
    /// Shared compressed image bytes in PNG, JPEG, WebP, GIF, BMP, ICO, or SVG/SVGZ.
    Bytes(Arc<[u8]>),
    /// Inline `data:image/...` URI (base64 raster or SVG markup).
    DataUri(String),
    /// Local filesystem image path decoded synchronously via Rune codecs.
    FilePath(String),
}

impl ImageSource {
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

impl From<Pixels> for ImageSource {
    fn from(pixels: Pixels) -> Self {
        Self::Pixels(pixels)
    }
}

impl From<&'static [u8]> for ImageSource {
    fn from(bytes: &'static [u8]) -> Self {
        Self::Static(bytes)
    }
}

impl From<Arc<[u8]>> for ImageSource {
    fn from(bytes: Arc<[u8]>) -> Self {
        Self::Bytes(bytes)
    }
}

impl From<Vec<u8>> for ImageSource {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Bytes(Arc::from(bytes))
    }
}

#[derive(Clone, Default)]
pub(crate) struct ResolvedMedia {
    pub(crate) pixels: Option<Pixels>,
    pub(crate) intrinsic: Option<[u32; 2]>,
    pub(crate) failed: bool,
}

#[derive(Clone)]
struct MediaDecodeCache {
    fingerprint: u64,
    media: ResolvedMedia,
}

#[inline]
fn hash_fnv1a_update(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h ^= u64::from(b);
        *h = h.wrapping_mul(0x100000001b3);
    }
}

fn fingerprint_bytes(tag: u8, bytes: &[u8], max_side: u32) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ u64::from(tag);
    (bytes.len() as u64).hash(&mut FnvHasher(&mut h));
    max_side.hash(&mut FnvHasher(&mut h));
    if bytes.len() <= 256 {
        hash_fnv1a_update(&mut h, bytes);
    } else {
        let mid = bytes.len() / 2;
        hash_fnv1a_update(&mut h, &bytes[..64]);
        hash_fnv1a_update(&mut h, &bytes[mid.saturating_sub(32)..mid + 32]);
        hash_fnv1a_update(&mut h, &bytes[bytes.len() - 64..]);
    }
    h
}

struct FnvHasher<'a>(&'a mut u64);

impl Hasher for FnvHasher<'_> {
    fn finish(&self) -> u64 {
        *self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        hash_fnv1a_update(self.0, bytes);
    }
}

fn fingerprint_static(bytes: &'static [u8], max_side: u32) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ 0x11;
    (bytes.as_ptr() as usize, bytes.len(), max_side).hash(&mut FnvHasher(&mut h));
    h
}

fn fingerprint_str(tag: u8, s: &str, max_side: u32) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ u64::from(tag);
    (s.as_bytes(), max_side).hash(&mut FnvHasher(&mut h));
    h
}

/// Decodes an RFC 4648 base64 payload (ignoring ASCII whitespace).
pub(crate) fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() / 4) * 3);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1u32 << bits) - 1;
        }
    }
    if out.is_empty() && !input.trim().trim_end_matches('=').is_empty() {
        return None;
    }
    Some(out)
}

fn percent_decode(input: &str) -> Vec<u8> {
    let raw = input.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            let hex_val = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(hi), Some(lo)) = (hex_val(raw[i + 1]), hex_val(raw[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(raw[i]);
        i += 1;
    }
    out
}

/// Parses an inline `data:image/...` URI into compressed image bytes.
pub(crate) fn parse_data_uri(uri: &str) -> Option<Vec<u8>> {
    let rest = uri.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    let mime_part = meta.split(';').next().unwrap_or("").trim();
    if !mime_part.starts_with("image/") {
        return None;
    }
    let is_base64 = meta.split(';').any(|p| p.trim().eq_ignore_ascii_case("base64"));
    if is_base64 {
        decode_base64(payload)
    } else if mime_part.eq_ignore_ascii_case("image/svg+xml") {
        Some(percent_decode(payload))
    } else {
        None
    }
}

fn is_svg_bytes(bytes: &[u8]) -> bool {
    let trimmed = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let idx = trimmed
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
        .unwrap_or(trimmed.len());
    let head = &trimmed[idx..];
    head.get(..4).is_some_and(|p| p.eq_ignore_ascii_case(b"<svg"))
        || head.get(..5).is_some_and(|p| p.eq_ignore_ascii_case(b"<?xml"))
}

/// Decodes encoded raster or SVG bytes synchronously into straight-alpha RGBA8 `Pixels`.
pub(crate) fn decode_bytes_to_pixels(bytes: &[u8], max_side: u32) -> Option<(Pixels, [u32; 2])> {
    if bytes.is_empty() {
        return None;
    }
    let capped_side = max_side.clamp(32, 4096);
    let decoded = if is_svg_bytes(bytes) {
        svg_rgba_with_options(bytes, &SvgRasterOptions::new(capped_side)).ok()
    } else if bytes.starts_with(&[0x1f, 0x8b]) {
        svg_rgba_with_options(bytes, &SvgRasterOptions::new(capped_side)).ok()
    } else {
        let limits = ImageLimits::new()
            .with_max_side(capped_side)
            .with_max_source_side(8192);
        raster_rgba_contain(bytes, capped_side, capped_side, limits).ok()
    };
    let (w, h, rgba) = decoded?;
    if w == 0 || h == 0 || rgba.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    let pixels = Pixels::from_rgba(w, h, rgba);
    Some((pixels, [w, h]))
}

/// Resolves image media with `WidgetStore`-backed caching keyed by `(scope, store_key, slot)`.
pub(crate) fn resolve_media(
    cx: &UiCtx,
    store_key: &str,
    slot: &str,
    source: &ImageSource,
    src_str: &str,
    max_side: u32,
) -> ResolvedMedia {
    if let ImageSource::Pixels(p) = source {
        let (w, h) = p.size();
        return ResolvedMedia {
            pixels: Some(p.clone()),
            intrinsic: (w > 0 && h > 0).then_some([w, h]),
            failed: false,
        };
    }

    let (fingerprint, is_explicit_source) = match source {
        ImageSource::Pixels(_) => unreachable!(),
        ImageSource::Static(bytes) => (fingerprint_static(bytes, max_side), true),
        ImageSource::Bytes(bytes) => (fingerprint_bytes(0x22, bytes, max_side), true),
        ImageSource::DataUri(uri) => (fingerprint_str(0x33, uri, max_side), true),
        ImageSource::FilePath(path) => (fingerprint_str(0x44, path, max_side), true),
        ImageSource::None => {
            if src_str == "error" {
                return ResolvedMedia {
                    pixels: None,
                    intrinsic: None,
                    failed: true,
                };
            }
            if src_str.starts_with("data:image/") {
                (fingerprint_str(0x33, src_str, max_side), true)
            } else if !src_str.is_empty()
                && !src_str.starts_with("http://")
                && !src_str.starts_with("https://")
                && Path::new(src_str).is_file()
            {
                (fingerprint_str(0x44, src_str, max_side), true)
            } else {
                return ResolvedMedia::default();
            }
        }
    };

    let store = cx.store();
    let scope = cx.scope();
    let cache_key = format!("{store_key}/__media/{slot}");
    if let Some(cached) = store.get::<MediaDecodeCache>(scope, &cache_key)
        && cached.fingerprint == fingerprint
    {
        return cached.media;
    }

    let decoded = match source {
        ImageSource::Static(bytes) => decode_bytes_to_pixels(bytes, max_side),
        ImageSource::Bytes(bytes) => decode_bytes_to_pixels(bytes, max_side),
        ImageSource::DataUri(uri) => {
            parse_data_uri(uri).and_then(|b| decode_bytes_to_pixels(&b, max_side))
        }
        ImageSource::FilePath(path) => {
            std::fs::read(path).ok().and_then(|b| decode_bytes_to_pixels(&b, max_side))
        }
        ImageSource::None => {
            if src_str.starts_with("data:image/") {
                parse_data_uri(src_str).and_then(|b| decode_bytes_to_pixels(&b, max_side))
            } else {
                std::fs::read(src_str)
                    .ok()
                    .and_then(|b| decode_bytes_to_pixels(&b, max_side))
            }
        }
        ImageSource::Pixels(_) => unreachable!(),
    };

    let media = match decoded {
        Some((pixels, intrinsic)) => ResolvedMedia {
            pixels: Some(pixels),
            intrinsic: Some(intrinsic),
            failed: false,
        },
        None => ResolvedMedia {
            pixels: None,
            intrinsic: None,
            failed: is_explicit_source,
        },
    };
    store.set(scope, &cache_key, MediaDecodeCache { fingerprint, media: media.clone() });
    media
}
