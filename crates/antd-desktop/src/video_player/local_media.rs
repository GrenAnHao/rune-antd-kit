//! Local video path normalization, safe magic-byte container sniffing, zero-RAM-copy
//! seekable `ByteStream` wrapping for mismatched/extensionless files, actionable local-file
//! failure diagnostics, and Web CPU-first boot guards for [`VideoPlayer`](super::VideoPlayer).

use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::io::{self, Read, Seek, SeekFrom};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};

use antd_tokens::types::Placement;
use rune::{MediaSource, RenderTier, RendererKind};
#[cfg(not(target_arch = "wasm32"))]
use rune::{ByteStream, MediaStream};

use crate::locale::VideoPlayerLocale;

/// ASF/WMV header object GUID (`75B22630-668E-11CF-A6D9-00AA0062CE6C`, little-endian).
#[cfg(any(not(target_arch = "wasm32"), test))]
const ASF_HEADER_GUID: [u8; 16] = [
    0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11, 0xA6, 0xD9, 0x00, 0xAA, 0x00, 0x62, 0xCE, 0x6C,
];

/// Container format identified from a file's leading magic bytes.
#[cfg(any(not(target_arch = "wasm32"), test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DetectedContainer {
    pub(crate) ext: &'static str,
    pub(crate) mime: &'static str,
    pub(crate) label: &'static str,
    pub(crate) playable: bool,
}

/// Returns `true` when `path` uses a Windows UNC share (`\\server\share`, `//server/share`) or
/// Win32/NT device namespace (`\\.\...`, `\\?\...`, `\??\...`) so we never bypass Rune's local-
/// disk safety check by opening remote/device paths directly.
#[cfg(any(not(target_arch = "wasm32"), test))]
pub(crate) fn is_unc_or_device_path(path: &Path) -> bool {
    let Some(raw) = path.to_str() else {
        return true;
    };
    let trimmed = raw.trim_start();
    let check = |s: &str| {
        let b = s.as_bytes();
        let two_seps =
            b.len() >= 2 && matches!(b[0], b'\\' | b'/') && matches!(b[1], b'\\' | b'/');
        let nt_prefix = b.len() >= 3
            && matches!(b[0], b'\\' | b'/')
            && b[1] == b'?'
            && b[2] == b'?'
            && (b.len() == 3 || matches!(b[3], b'\\' | b'/'));
        two_seps || nt_prefix
    };
    check(raw) || check(trimmed)
}

/// Strips Windows extended-length verbatim disk prefixes (`\\?\C:\...` -> `C:\...`) while
/// preserving UNC paths (`\\?\UNC\...` or `\\server\share`) untouched so backend local-path
/// safety checks stay intact.
pub(crate) fn normalize_local_path(path: &Path) -> PathBuf {
    if let Some(raw) = path.to_str()
        && let Some(rest) = raw.strip_prefix(r"\\?\")
    {
        let b = rest.as_bytes();
        if b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && matches!(b[2], b'\\' | b'/')
        {
            return PathBuf::from(rest);
        }
    }
    path.to_path_buf()
}

/// Sniffs a media container's true format from up to 512 leading bytes.
#[cfg(any(not(target_arch = "wasm32"), test))]
pub(crate) fn sniff_container_magic(bytes: &[u8]) -> Option<DetectedContainer> {
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        // Skip ISO BMFF still-image / image-sequence brands (HEIF/HEIC/AVIF) so image files
        // are not misclassified as unfinalized MP4 videos missing a `moov` atom.
        if matches!(
            brand,
            b"heic"
                | b"heix"
                | b"heim"
                | b"heis"
                | b"hevc"
                | b"hevx"
                | b"mif1"
                | b"msf1"
                | b"avif"
                | b"avis"
        ) {
            return None;
        }
        if brand == b"qt  " {
            return Some(DetectedContainer {
                ext: "mov",
                mime: "video/quicktime",
                label: "MOV",
                playable: true,
            });
        }
        return Some(DetectedContainer {
            ext: "mp4",
            mime: "video/mp4",
            label: "MP4",
            playable: true,
        });
    }
    if bytes.len() >= 4 && bytes[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        let head = &bytes[..bytes.len().min(64)];
        if head.windows(4).any(|w| w.eq_ignore_ascii_case(b"webm")) {
            return Some(DetectedContainer {
                ext: "webm",
                mime: "video/webm",
                label: "WebM",
                playable: true,
            });
        }
        return Some(DetectedContainer {
            ext: "mkv",
            mime: "video/x-matroska",
            label: "Matroska (MKV)",
            playable: true,
        });
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"AVI " {
        return Some(DetectedContainer {
            ext: "avi",
            mime: "video/x-msvideo",
            label: "AVI",
            playable: true,
        });
    }
    if bytes.len() >= 16 && bytes[0..16] == ASF_HEADER_GUID {
        return Some(DetectedContainer {
            ext: "wmv",
            mime: "video/x-ms-wmv",
            label: "WMV/ASF",
            playable: true,
        });
    }
    if bytes.len() >= 4 && &bytes[0..4] == b"OggS" {
        return Some(DetectedContainer {
            ext: "ogv",
            mime: "video/ogg",
            label: "Ogg",
            playable: true,
        });
    }
    if bytes.len() >= 4 && bytes[0..4] == [0x00, 0x00, 0x01, 0xBA] {
        return Some(DetectedContainer {
            ext: "mpg",
            mime: "video/mpeg",
            label: "MPEG-PS",
            playable: true,
        });
    }
    if bytes.len() >= 377 && bytes[0] == 0x47 && bytes[188] == 0x47 && bytes[376] == 0x47 {
        return Some(DetectedContainer {
            ext: "ts",
            mime: "video/mp2t",
            label: "MPEG-TS",
            playable: true,
        });
    }
    if bytes.len() >= 389 && bytes[4] == 0x47 && bytes[196] == 0x47 && bytes[388] == 0x47 {
        return Some(DetectedContainer {
            ext: "m2ts",
            mime: "video/mp2t",
            label: "MPEG-TS (M2TS)",
            playable: true,
        });
    }
    if bytes.len() >= 4 && &bytes[0..3] == b"FLV" {
        return Some(DetectedContainer {
            ext: "flv",
            mime: "video/x-flv",
            label: "FLV",
            playable: false,
        });
    }
    None
}

/// Returns `true` when `path_ext` (lowercased, without leading dot) maps to the same demuxer
/// handler family as `detected`.
#[cfg(any(not(target_arch = "wasm32"), test))]
pub(crate) fn extension_matches_container(
    path_ext: Option<&str>,
    detected: DetectedContainer,
) -> bool {
    let Some(ext) = path_ext else {
        return false;
    };
    match detected.ext {
        "mp4" => matches!(
            ext,
            "mp4" | "m4v" | "mp4v" | "mov" | "3gp" | "3g2" | "3gpp" | "3gp2" | "m4a"
        ),
        "mov" => matches!(ext, "mov" | "mp4" | "m4v"),
        "webm" | "mkv" => matches!(ext, "webm" | "mkv" | "mk3d"),
        "avi" => ext == "avi",
        "wmv" => ext == "wmv",
        "ogv" => matches!(ext, "ogv" | "ogg"),
        "mpg" => matches!(ext, "mpg" | "mpeg" | "vob"),
        "ts" | "m2ts" => matches!(ext, "ts" | "m2ts" | "mts" | "m2t"),
        _ => ext == detected.ext,
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct LocalFileByteStream {
    file: Mutex<std::fs::File>,
    len: u64,
    mime: &'static str,
    ext: &'static str,
}

#[cfg(not(target_arch = "wasm32"))]
impl ByteStream for LocalFileByteStream {
    fn len(&self) -> u64 {
        self.len
    }

    fn mime(&self) -> &str {
        self.mime
    }

    fn ext(&self) -> &str {
        self.ext
    }

    fn read_at(&self, offset: u64, dst: &mut [u8]) -> io::Result<usize> {
        if offset >= self.len || dst.is_empty() {
            return Ok(0);
        }
        let max_len = (self.len - offset).min(dst.len() as u64) as usize;
        let clamped = &mut dst[..max_len];
        let mut file = self
            .file
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        file.seek(SeekFrom::Start(offset))?;
        loop {
            match file.read(clamped) {
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                other => return other,
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_header_bytes(file: &mut std::fs::File) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(0))?;
    let mut buf = vec![0u8; 512];
    let mut total = 0usize;
    while total < buf.len() {
        match file.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    buf.truncate(total);
    Ok(buf)
}

#[cfg(not(target_arch = "wasm32"))]
fn wrap_file_stream(
    mut file: std::fs::File,
    len: u64,
    detected: DetectedContainer,
) -> MediaSource {
    let _ = file.seek(SeekFrom::Start(0));
    MediaSource::Stream(MediaStream::new(Arc::new(LocalFileByteStream {
        file: Mutex::new(file),
        len,
        mime: detected.mime,
        ext: detected.ext,
    })))
}

/// Prepares a local disk path for playback:
/// - Strips Windows verbatim `\\?\X:\...` prefixes so Rune's local-path validator accepts them.
/// - Sniffs container magic bytes; when a file's actual playable container disagrees with its
///   extension (or the file has no recognized extension), wraps the disk file in a seekable,
///   zero-RAM-copy [`ByteStream`] tagged with the true container extension so strict extension-
///   matched platform resolvers (such as Windows Media Foundation) open it cleanly.
pub(crate) fn prepare_local_media_source(path: &Path) -> MediaSource {
    let norm = normalize_local_path(path);
    #[cfg(not(target_arch = "wasm32"))]
    {
        if !is_unc_or_device_path(&norm)
            && let Ok(mut file) = std::fs::File::open(&norm)
            && let Ok(meta) = file.metadata()
            && meta.is_file()
            && meta.len() > 0
            && let Ok(header) = read_header_bytes(&mut file)
            && let Some(detected) = sniff_container_magic(&header)
            && detected.playable
        {
            let path_ext = norm
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if !extension_matches_container(path_ext.as_deref(), detected) {
                return wrap_file_stream(file, meta.len(), detected);
            }
        }
    }
    MediaSource::File(norm)
}

/// Opens a readable local media file directly through `std::fs::File::open` wrapped in a seekable
/// [`ByteStream`]. Used as a one-shot fallback when Windows `MFCreateFile` rejects a readable file
/// with a sharing violation (`0x80070020`) because another process holds write access.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn open_local_file_as_stream(path: &Path) -> Option<MediaSource> {
    let norm = normalize_local_path(path);
    if is_unc_or_device_path(&norm) {
        return None;
    }
    let mut file = std::fs::File::open(&norm).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let header = read_header_bytes(&mut file).ok()?;
    let detected = sniff_container_magic(&header)?;
    if !detected.playable {
        return None;
    }
    Some(wrap_file_stream(file, meta.len(), detected))
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn open_local_file_as_stream(_path: &Path) -> Option<MediaSource> {
    None
}

/// Returns `true` when `err` indicates a Windows file-sharing violation from `MFCreateFile`.
pub(crate) fn is_sharing_violation_error(err: &str) -> bool {
    let lower = err.to_ascii_lowercase();
    lower.contains("0x80070020")
        || lower.contains("being used by another process")
        || lower.contains("sharing violation")
}

/// Returns `true` when `err` is Rune's transient web `Clock::Virtual` probe error triggered when
/// `CpuCanvas` paints a downscaled HiDPI boot frame via `paint_at_scale` before GPU handover.
pub(crate) fn is_web_headless_probe_error(err: &str) -> bool {
    err.to_ascii_lowercase()
        .contains("headless media probing")
}

/// Returns `true` when Web `VideoPlayer` should defer attaching `El::video` for a transient
/// `CpuFirst` boot frame (`RendererKind::Cpu` with unsettled `render_tier == None`) so Rune's
/// downscaled `paint_at_scale` walk does not trigger a permanent `Clock::Virtual` probe failure
/// before WebGPU/WebGL2 handover or permanent CPU settlement.
pub(crate) const fn should_defer_web_video_mount(
    is_wasm: bool,
    renderer_kind: RendererKind,
    render_tier: Option<RenderTier>,
) -> bool {
    is_wasm && matches!(renderer_kind, RendererKind::Cpu) && render_tier.is_none()
}

/// Returns `true` when Web `VideoPlayer` runs on Rune's settled `SoftwareCpu` Canvas2D fallback
/// (`wasm32` + `RendererKind::Cpu` + `RenderTier::SoftwareCpu`), where `CpuCanvas` composites
/// `<video>` onto the 2D canvas after uploading UI pixels. In that fallback, chrome bars and
/// active subtitles dock outside the video rectangle so controls are never occluded by video.
pub(crate) const fn is_web_software_cpu_video(
    is_wasm: bool,
    renderer_kind: RendererKind,
    render_tier: Option<RenderTier>,
) -> bool {
    is_wasm
        && matches!(renderer_kind, RendererKind::Cpu)
        && matches!(render_tier, Some(RenderTier::SoftwareCpu))
}

/// Resolves placement and anchor gap for control-bar selector popups (speed, subtitles, chapters,
/// audio tracks, fit mode). Anchors downward (`BottomRight`, `gap = 8.0`) on Web `SoftwareCpu`
/// where Canvas2D `<video>` paints over the stage above the control bar.
pub(crate) const fn resolve_selector_popup_placement(
    web_cpu_dock: bool,
    is_live: bool,
) -> (Placement, f32) {
    if web_cpu_dock {
        (Placement::BottomRight, 8.0)
    } else {
        (Placement::TopRight, if is_live { 8.0 } else { 28.0 })
    }
}

/// Resolves placement and anchor gap for the scrub hover preview card. Anchors below the scrub
/// rail (`Bottom`, `gap = 8.0`) on Web `SoftwareCpu` so it never overlaps the Canvas2D video stage.
pub(crate) const fn resolve_hover_preview_placement(web_cpu_dock: bool) -> (Placement, f32) {
    if web_cpu_dock {
        (Placement::Bottom, 8.0)
    } else {
        (Placement::Top, 10.0)
    }
}

/// Inspects top-level ISO BMFF boxes using bounded seek-only I/O (at most 128 boxes).
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mp4BoxScan {
    has_ftyp: bool,
    has_moov: bool,
    has_mdat: bool,
    has_moof: bool,
}

#[cfg(not(target_arch = "wasm32"))]
fn scan_mp4_top_boxes(file: &mut std::fs::File, file_len: u64) -> io::Result<Mp4BoxScan> {
    let mut scan = Mp4BoxScan::default();
    let mut pos = 0u64;
    let mut hdr = [0u8; 8];
    let mut ext = [0u8; 8];

    for _ in 0..128 {
        if pos.saturating_add(8) > file_len {
            break;
        }
        file.seek(SeekFrom::Start(pos))?;
        if file.read_exact(&mut hdr).is_err() {
            break;
        }
        let size32 = u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
        let btype = &hdr[4..8];
        match btype {
            b"ftyp" => scan.has_ftyp = true,
            b"moov" => scan.has_moov = true,
            b"mdat" => scan.has_mdat = true,
            b"moof" => scan.has_moof = true,
            _ => {}
        }
        let box_size: u64 = if size32 == 1 {
            if pos.saturating_add(16) > file_len {
                break;
            }
            if file.read_exact(&mut ext).is_err() {
                break;
            }
            let s64 = u64::from_be_bytes(ext);
            if s64 < 16 {
                break;
            }
            s64
        } else if size32 == 0 {
            // Extends to EOF.
            break;
        } else if size32 < 8 {
            break;
        } else {
            u64::from(size32)
        };
        let Some(next) = pos.checked_add(box_size) else {
            break;
        };
        if next <= pos || next > file_len {
            break;
        }
        pos = next;
    }
    Ok(scan)
}

/// Produces a clearer, localized explanation when a local media file fails to decode (for example
/// an empty 0-byte file, an unfinalized MP4 recording missing its `moov` index atom, an empty
/// fragmented MP4 without `moof` segments, or an unsupported container like FLV).
///
/// Runs bounded seek-only header inspection once per failure; returns `None` when the backend's
/// original error message is already the best explanation.
pub(crate) fn diagnose_local_file_failure(
    path: &Path,
    raw_err: &str,
    loc: &VideoPlayerLocale,
) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (path, raw_err, loc);
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let norm = normalize_local_path(path);
        if is_unc_or_device_path(&norm) {
            return None;
        }
        let mut file = std::fs::File::open(&norm).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        let len = meta.len();
        if len == 0 {
            return Some(loc.error_empty_file.clone());
        }
        let header = read_header_bytes(&mut file).ok()?;
        match sniff_container_magic(&header) {
            Some(detected) if !detected.playable => {
                Some(loc.format_unsupported_container(detected.label))
            }
            Some(detected) if matches!(detected.ext, "mp4" | "mov") => {
                let scan = scan_mp4_top_boxes(&mut file, len).ok()?;
                if scan.has_ftyp && !scan.has_moov {
                    return Some(loc.error_mp4_missing_moov.clone());
                }
                if scan.has_ftyp && scan.has_moov && !scan.has_mdat && !scan.has_moof {
                    return Some(loc.error_mp4_no_media_data.clone());
                }
                None
            }
            None => {
                let lower = raw_err.to_ascii_lowercase();
                if lower.contains("can't read this format")
                    || lower.contains("unsupported")
                    || lower.contains("format")
                {
                    Some(loc.error_unrecognized_format.clone())
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}
