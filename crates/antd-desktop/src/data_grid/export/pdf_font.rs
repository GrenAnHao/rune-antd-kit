//! Pure-Rust (`#![forbid(unsafe_code)]`, zero external deps) TrueType / OpenType-TT (`sfnt` &
//! `ttc`) subsetter and PDF 1.4 `Type0` / `CIDFontType2` (`Identity-H`) font encoder with `/ToUnicode`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::rc::Rc;

/// PDF font embedding policy for CJK and Unicode text.
#[derive(Clone, Debug, Default)]
pub enum GridPdfFont {
    #[default]
    SystemFallback,
    Bytes { data: Rc<[u8]>, face_index: u32 },
    AsciiOnly,
}

/// Options controlling PDF export output and font embedding.
#[derive(Clone, Debug)]
pub struct GridPdfExportOptions {
    pub include_headers: bool,
    pub include_group_headers: bool,
    pub font: GridPdfFont,
}
impl Default for GridPdfExportOptions {
    fn default() -> Self {
        Self { include_headers: true, include_group_headers: true, font: GridPdfFont::SystemFallback }
    }
}

/// Result returned from PDF export indicating whether non-ASCII text fell back to ASCII Helvetica.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridPdfExportResult {
    pub bytes: Vec<u8>,
    pub font_fallback_ascii: bool,
}

/// Embedded font payload ready to be written into a PDF 1.4 document.
pub(crate) struct EmbeddedPdfFont {
    pub base_font_name: String,
    pub subset_ttf: Vec<u8>,
    pub char_to_new_gid: BTreeMap<char, u16>,
    pub widths_1000: Vec<u16>,
    pub ascent_1000: i16,
    pub descent_1000: i16,
    pub cap_height_1000: i16,
    pub bbox_1000: [i16; 4],
    pub default_width_1000: u16,
}

impl EmbeddedPdfFont {
    pub(crate) fn encode_hex(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len() * 4 + 2);
        out.push('<');
        for ch in text.chars() { let _ = write!(out, "{:04X}", self.char_to_new_gid.get(&ch).copied().unwrap_or(0)); }
        out.push('>');
        out
    }

    pub(crate) fn fit_text(&self, text: &str, font_size: f32, max_w: f32) -> String {
        if self.measure_width(text, font_size) <= max_w || text.is_empty() { return text.to_owned(); }
        let budget = (max_w - self.measure_width("...", font_size)).max(0.0);
        let (mut out, mut acc) = (String::new(), 0.0_f32);
        for ch in text.chars() {
            let cw = self.char_width(ch, font_size);
            if acc + cw > budget { break; }
            out.push(ch);
            acc += cw;
        }
        out.push_str("...");
        out
    }

    pub(crate) fn char_width(&self, ch: char, font_size: f32) -> f32 {
        let gid = self.char_to_new_gid.get(&ch).copied().unwrap_or(0) as usize;
        self.widths_1000.get(gid).copied().unwrap_or(self.default_width_1000) as f32 * font_size / 1000.0
    }
    pub(crate) fn measure_width(&self, text: &str, font_size: f32) -> f32 {
        text.chars().map(|ch| self.char_width(ch, font_size)).sum()
    }

    pub(crate) fn to_unicode_cmap(&self) -> String {
        let mut entries: Vec<(u16, char)> = self.char_to_new_gid.iter().filter(|(_, g)| **g != 0).map(|(&c, &g)| (g, c)).collect();
        entries.sort_by_key(|&(g, _)| g);
        let mut s = String::from("/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n");
        for chunk in entries.chunks(100) {
            let _ = writeln!(s, "{} beginbfchar", chunk.len());
            for &(gid, ch) in chunk {
                let mut u16_buf = [0u16; 2];
                let _ = write!(s, "<{gid:04X}> <");
                for &u in ch.encode_utf16(&mut u16_buf).iter() { let _ = write!(s, "{u:04X}"); }
                s.push_str(">\n");
            }
            s.push_str("endbfchar\n");
        }
        s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
        s
    }

    pub(crate) fn widths_pdf_array(&self) -> String {
        if self.widths_1000.len() <= 1 { return "[]".into(); }
        let body = self.widths_1000.iter().map(u16::to_string).collect::<Vec<_>>().join(" ");
        format!("[0 [{body}]]")
    }
}

pub(crate) fn resolve_and_subset_pdf_font(font: &GridPdfFont, used_chars: &BTreeSet<char>) -> Option<EmbeddedPdfFont> {
    match font {
        GridPdfFont::AsciiOnly => None,
        GridPdfFont::Bytes { data, face_index } => subset_ttf_for_pdf(data, *face_index, used_chars),
        GridPdfFont::SystemFallback => discover_and_subset_system_cjk_font(used_chars),
    }
}

fn discover_and_subset_system_cjk_font(used_chars: &BTreeSet<char>) -> Option<EmbeddedPdfFont> {
    #[cfg(target_os = "windows")]
    const CANDIDATES: &[(&str, u32)] = &[
        ("C:\\Windows\\Fonts\\simhei.ttf", 0), ("C:\\Windows\\Fonts\\Deng.ttf", 0),
        ("C:\\Windows\\Fonts\\msyh.ttc", 0), ("C:\\Windows\\Fonts\\simsun.ttc", 0),
        ("C:\\Windows\\Fonts\\NotoSansSC-VF.ttf", 0),
    ];
    #[cfg(target_os = "macos")]
    const CANDIDATES: &[(&str, u32)] = &[
        ("/System/Library/Fonts/PingFang.ttc", 0), ("/System/Library/Fonts/Hiragino Sans GB.ttc", 0),
        ("/System/Library/Fonts/STHeiti Light.ttc", 0), ("/Library/Fonts/Arial Unicode.ttf", 0),
    ];
    #[cfg(all(unix, not(target_os = "macos")))]
    const CANDIDATES: &[(&str, u32)] = &[
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/truetype/noto/NotoSansSC-Regular.ttf", 0),
        ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
    ];
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    const CANDIDATES: &[(&str, u32)] = &[];

    for &(path, idx) in CANDIDATES {
        if let Ok(bytes) = std::fs::read(path) && bytes.len() > 64
            && let Some(embedded) = subset_ttf_for_pdf(&bytes, idx, used_chars)
        {
            return Some(embedded);
        }
    }
    None
}

#[inline] fn u16_be(b: &[u8], off: usize) -> Option<u16> { let s = b.get(off..off + 2)?; Some(u16::from_be_bytes([s[0], s[1]])) }
#[inline] fn i16_be(b: &[u8], off: usize) -> Option<i16> { u16_be(b, off).map(|v| v as i16) }
#[inline] fn u32_be(b: &[u8], off: usize) -> Option<u32> { let s = b.get(off..off + 4)?; Some(u32::from_be_bytes([s[0], s[1], s[2], s[3]])) }

fn parse_sfnt_tables(font: &[u8], face_index: u32) -> Option<BTreeMap<[u8; 4], &[u8]>> {
    let sfnt_off = if font.get(0..4) == Some(b"ttcf") {
        let num = u32_be(font, 8)?;
        u32_be(font, 12 + face_index.min(num.saturating_sub(1)) as usize * 4)? as usize
    } else { 0 };
    let num_tables = u16_be(font, sfnt_off + 4)? as usize;
    let mut tables = BTreeMap::new();
    for i in 0..num_tables {
        let rec = sfnt_off + 12 + i * 16;
        let tag: [u8; 4] = font.get(rec..rec + 4)?.try_into().ok()?;
        let off = u32_be(font, rec + 8)? as usize;
        let len = u32_be(font, rec + 12)? as usize;
        tables.insert(tag, font.get(off..off.checked_add(len)?)?);
    }
    Some(tables)
}

fn find_unicode_cmap(cmap: &[u8]) -> Option<(u16, &[u8])> {
    let (num, mut best_f4) = (u16_be(cmap, 2)? as usize, None);
    for i in 0..num {
        let rec = 4 + i * 8;
        let (plat, enc, off) = (u16_be(cmap, rec)?, u16_be(cmap, rec + 2)?, u32_be(cmap, rec + 4)? as usize);
        let sub = cmap.get(off..)?;
        let fmt = u16_be(sub, 0)?;
        if fmt == 12 && ((plat == 3 && enc == 10) || (plat == 0 && matches!(enc, 4 | 6))) { return Some((12, sub)); }
        if fmt == 4 && ((plat == 3 && enc == 1) || plat == 0) { best_f4 = Some(sub); }
    }
    best_f4.map(|s| (4, s))
}

fn cmap_lookup(fmt: u16, sub: &[u8], ch: char) -> Option<u16> {
    let cp = ch as u32;
    if fmt == 12 {
        let (mut lo, mut hi) = (0usize, u32_be(sub, 12)? as usize);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let rec = 16 + mid * 12;
            let (start, end, start_gid) = (u32_be(sub, rec)?, u32_be(sub, rec + 4)?, u32_be(sub, rec + 8)?);
            if cp < start { hi = mid; } else if cp > end { lo = mid + 1; } else { return u16::try_from(start_gid + (cp - start)).ok(); }
        }
        return None;
    }
    if fmt == 4 && cp <= 0xFFFF {
        let c = cp as u16;
        let seg_x2 = u16_be(sub, 6)? as usize;
        let (ends, starts, deltas, ros) = (14, 16 + seg_x2, 16 + seg_x2 * 2, 16 + seg_x2 * 3);
        for i in 0..seg_x2 / 2 {
            if c > u16_be(sub, ends + i * 2)? { continue; }
            let start_c = u16_be(sub, starts + i * 2)?;
            if c < start_c { return None; }
            let delta = i16_be(sub, deltas + i * 2)?;
            let ro_pos = ros + i * 2;
            let ro = u16_be(sub, ro_pos)? as usize;
            if ro == 0 { return Some((c as i32 + delta as i32) as u16); }
            let gid = u16_be(sub, ro_pos + ro + (c - start_c) as usize * 2)?;
            return Some(if gid == 0 { 0 } else { (gid as i32 + delta as i32) as u16 });
        }
    }
    None
}

fn glyph_range(loca: &[u8], long_loca: bool, gid: usize) -> Option<(usize, usize)> {
    let (a, b) = if long_loca {
        (u32_be(loca, gid * 4)? as usize, u32_be(loca, (gid + 1) * 4)? as usize)
    } else {
        (u16_be(loca, gid * 2)? as usize * 2, u16_be(loca, (gid + 1) * 2)? as usize * 2)
    };
    Some((a, b.max(a)))
}

fn collect_composite_refs(glyph: &[u8]) -> Vec<(usize, u16)> {
    let mut out = Vec::new();
    if i16_be(glyph, 0).is_none_or(|n| n >= 0) { return out; }
    let mut pos = 10usize;
    while let (Some(flags), Some(gid)) = (u16_be(glyph, pos), u16_be(glyph, pos + 2)) {
        out.push((pos + 2, gid));
        pos += 4 + if flags & 0x0001 != 0 { 4 } else { 2 };
        pos += if flags & 0x0008 != 0 { 2 } else if flags & 0x0040 != 0 { 4 } else if flags & 0x0080 != 0 { 8 } else { 0 };
        if flags & 0x0020 == 0 { break; }
    }
    out
}

pub(crate) fn sfnt_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut chunks = data.chunks_exact(4);
    for c in &mut chunks { sum = sum.wrapping_add(u32::from_be_bytes([c[0], c[1], c[2], c[3]])); }
    if !chunks.remainder().is_empty() {
        let mut last = [0u8; 4];
        last[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
        sum = sum.wrapping_add(u32::from_be_bytes(last));
    }
    sum
}

/// Builds a compact subsetted TrueType font containing only `used_chars` (+ `.notdef` & composites).
pub(crate) fn subset_ttf_for_pdf(font_bytes: &[u8], face_index: u32, used_chars: &BTreeSet<char>) -> Option<EmbeddedPdfFont> {
    let sfnt = parse_sfnt_tables(font_bytes, face_index)?;
    let (glyf, loca, head, hhea, maxp, hmtx, cmap) = (
        *sfnt.get(b"glyf")?, *sfnt.get(b"loca")?, *sfnt.get(b"head")?, *sfnt.get(b"hhea")?,
        *sfnt.get(b"maxp")?, *sfnt.get(b"hmtx")?, *sfnt.get(b"cmap")?,
    );
    let upem = u16_be(head, 18)?.max(1) as f32;
    let long_loca = u16_be(head, 50)? != 0;
    let num_glyphs = u16_be(maxp, 4)? as usize;
    let num_hmetrics = u16_be(hhea, 34)? as usize;
    let (ascent, descent) = (i16_be(hhea, 4).unwrap_or(800), i16_be(hhea, 6).unwrap_or(-200));
    let bbox = [i16_be(head, 36).unwrap_or(0), i16_be(head, 38).unwrap_or(-200), i16_be(head, 40).unwrap_or(1000), i16_be(head, 42).unwrap_or(800)];

    let (cmap_fmt, cmap_sub) = find_unicode_cmap(cmap)?;
    let (mut old_gids, mut char_to_old) = (BTreeSet::from([0u16]), BTreeMap::new());
    for &ch in used_chars {
        let gid = cmap_lookup(cmap_fmt, cmap_sub, ch).unwrap_or(0);
        if (gid as usize) < num_glyphs { old_gids.insert(gid); char_to_old.insert(ch, gid); }
    }
    let mut work: Vec<u16> = old_gids.iter().copied().collect();
    while let Some(gid) = work.pop() {
        if let Some((a, b)) = glyph_range(loca, long_loca, gid as usize) && b > a && let Some(slice) = glyf.get(a..b) {
            for (_, comp) in collect_composite_refs(slice) {
                if (comp as usize) < num_glyphs && old_gids.insert(comp) { work.push(comp); }
            }
        }
    }

    let (mut old_to_new, mut ordered_old) = (BTreeMap::new(), Vec::with_capacity(old_gids.len()));
    for (idx, old_gid) in old_gids.into_iter().enumerate() {
        old_to_new.insert(old_gid, u16::try_from(idx).ok()?);
        ordered_old.push(old_gid);
    }
    let new_num_glyphs = ordered_old.len() as u16;
    let char_to_new_gid = char_to_old.into_iter().map(|(ch, old)| (ch, old_to_new.get(&old).copied().unwrap_or(0))).collect();

    let (mut new_glyf, mut new_loca, mut new_hmtx, mut widths_1000) = (Vec::new(), Vec::with_capacity((ordered_old.len() + 1) * 4), Vec::with_capacity(ordered_old.len() * 4), Vec::with_capacity(ordered_old.len()));
    let last_adv = if num_hmetrics > 0 { u16_be(hmtx, (num_hmetrics - 1) * 4).unwrap_or(upem as u16) } else { upem as u16 };
    for &old_gid in &ordered_old {
        new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());
        if let Some((a, b)) = glyph_range(loca, long_loca, old_gid as usize) && b > a && let Some(raw_g) = glyf.get(a..b) {
            let mut buf = raw_g.to_vec();
            for (off, comp_old) in collect_composite_refs(&buf) {
                buf[off..off + 2].copy_from_slice(&old_to_new.get(&comp_old).copied().unwrap_or(0).to_be_bytes());
            }
            new_glyf.extend_from_slice(&buf);
            while new_glyf.len() % 4 != 0 { new_glyf.push(0); }
        }
        let og = old_gid as usize;
        let (adv, lsb) = if og < num_hmetrics {
            (u16_be(hmtx, og * 4).unwrap_or(last_adv), i16_be(hmtx, og * 4 + 2).unwrap_or(0))
        } else {
            (last_adv, i16_be(hmtx, num_hmetrics * 4 + (og - num_hmetrics) * 2).unwrap_or(0))
        };
        new_hmtx.extend_from_slice(&adv.to_be_bytes());
        new_hmtx.extend_from_slice(&lsb.to_be_bytes());
        widths_1000.push(((adv as f32 / upem) * 1000.0).round().clamp(0.0, 4000.0) as u16);
    }
    if new_glyf.is_empty() { new_glyf.extend_from_slice(&[0u8; 4]); }
    new_loca.extend_from_slice(&(new_glyf.len() as u32).to_be_bytes());

    let (mut new_head, mut new_hhea, mut new_maxp, mut new_post) = (head.to_vec(), hhea.to_vec(), maxp.to_vec(), vec![0u8; 32]);
    if new_head.len() < 54 || new_hhea.len() < 36 || new_maxp.len() < 6 { return None; }
    new_head[8..12].fill(0);
    new_head[50..52].copy_from_slice(&1u16.to_be_bytes());
    new_hhea[34..36].copy_from_slice(&new_num_glyphs.to_be_bytes());
    new_maxp[4..6].copy_from_slice(&new_num_glyphs.to_be_bytes());
    new_post[0..4].copy_from_slice(&0x0003_0000u32.to_be_bytes());

    let mut out_tables = vec![
        (*b"glyf", new_glyf), (*b"head", new_head), (*b"hhea", new_hhea), (*b"hmtx", new_hmtx),
        (*b"loca", new_loca), (*b"maxp", new_maxp), (*b"post", new_post),
    ];
    if let Some(os2) = sfnt.get(b"OS/2") { out_tables.push((*b"OS/2", os2.to_vec())); }
    out_tables.sort_by_key(|(tag, _)| *tag);

    let num_tables = out_tables.len() as u16;
    let (mut search_range, mut entry_selector) = (16u16, 0u16);
    while search_range.saturating_mul(2) <= num_tables.saturating_mul(16) { search_range *= 2; entry_selector += 1; }
    let header_len = 12 + num_tables as usize * 16;
    let mut subset = Vec::with_capacity(header_len + 4096);
    for v in [0x0001_0000u32] { subset.extend_from_slice(&v.to_be_bytes()); }
    for v in [num_tables, search_range, entry_selector, num_tables * 16 - search_range] { subset.extend_from_slice(&v.to_be_bytes()); }
    let (mut cursor, mut head_off, mut recs) = (header_len, 0usize, Vec::with_capacity(num_tables as usize * 16));
    for (tag, data) in &out_tables {
        if tag == b"head" { head_off = cursor; }
        recs.extend_from_slice(tag);
        recs.extend_from_slice(&sfnt_checksum(data).to_be_bytes());
        recs.extend_from_slice(&(cursor as u32).to_be_bytes());
        recs.extend_from_slice(&(data.len() as u32).to_be_bytes());
        cursor += (data.len() + 3) & !3;
    }
    subset.extend_from_slice(&recs);
    for (_, data) in &out_tables {
        subset.extend_from_slice(data);
        while subset.len() % 4 != 0 { subset.push(0); }
    }
    let adjust = 0xB1B0_AFBAu32.wrapping_sub(sfnt_checksum(&subset));
    if head_off + 12 <= subset.len() { subset[head_off + 8..head_off + 12].copy_from_slice(&adjust.to_be_bytes()); }

    let scale = |v: i16| ((v as f32 / upem) * 1000.0).round() as i16;
    let ascent_1000 = scale(ascent);
    Some(EmbeddedPdfFont {
        base_font_name: "AGRDAA+GridEmbeddedCJK".to_owned(),
        subset_ttf: subset,
        char_to_new_gid,
        default_width_1000: widths_1000.first().copied().unwrap_or(500),
        widths_1000,
        ascent_1000,
        descent_1000: scale(descent),
        cap_height_1000: ascent_1000.max(500),
        bbox_1000: bbox.map(scale),
    })
}
