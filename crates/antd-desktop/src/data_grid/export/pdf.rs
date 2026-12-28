//! Minimal PDF 1.4 table writer for VirtualDataGrid PDF export.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::io::Write as _;

use crate::data_grid::export::data::{column_titles, display_work_cells, effective_cell_text, visit_display_rows, with_text_cache};
use crate::data_grid::export::pdf_font::{
    EmbeddedPdfFont, GridPdfExportOptions, GridPdfExportResult, GridPdfFont, resolve_and_subset_pdf_font,
};
use crate::data_grid::view::group_headers::build_group_header_rows;
use crate::data_grid::{GridShared, GridStoreState};

const PAGE_W: f32 = 842.0;
const PAGE_H: f32 = 595.0;
const MARGIN: f32 = 24.0;
const ROW_H: f32 = 14.0;
const FONT_SIZE: f32 = 8.0;

struct PageGeom {
    xs: Vec<f32>,
    col_ws: Vec<f32>,
    columns: Vec<(String, usize)>,
    x_first: String,
    x_last: String,
    top: f32,
    header_h: f32,
    per_page: usize,
}

impl PageGeom {
    fn new(widths: &[f32], header_len: usize) -> Self {
        let avail_w = PAGE_W - 2.0 * MARGIN;
        let total_w: f32 = widths.iter().map(|w| w.max(1.0)).sum();
        let (mut xs, mut col_ws, mut acc) = (Vec::with_capacity(widths.len() + 1), Vec::with_capacity(widths.len()), MARGIN);
        xs.push(acc);
        for w in widths {
            let cw = avail_w * (w.max(1.0) / total_w);
            col_ws.push(cw);
            acc += cw;
            xs.push(acc);
        }
        let header_h = header_len as f32 * ROW_H;
        let per_page = ((PAGE_H - 2.0 * MARGIN - header_h - 4.0).max(ROW_H) / ROW_H).floor().max(1.0) as usize;
        let columns = (0..widths.len()).map(|i| {
            let max_chars = ((col_ws[i] - 4.0).max(4.0) / (FONT_SIZE * 0.52)).floor() as usize;
            (format!("{:.1}", xs[i] + 2.0), max_chars)
        }).collect();
        Self {
            x_first: format!("{:.1}", xs.first().copied().unwrap_or(MARGIN)),
            x_last: format!("{:.1}", xs.last().copied().unwrap_or(PAGE_W - MARGIN)),
            xs, col_ws, columns, top: PAGE_H - MARGIN, header_h, per_page,
        }
    }
}

// Private PDF table cell writer sharing page geometry and streaming output buffers.
#[allow(clippy::too_many_arguments)]
fn draw_cell(
    out: &mut String,
    geom: &PageGeom,
    ci: usize,
    baseline: &str,
    font_name: &str,
    text: &str,
    embedded: Option<&EmbeddedPdfFont>,
    has_non_ascii: &mut bool,
) {
    if text.is_empty() { return; }
    let Some((x_text, max_chars)) = geom.columns.get(ci) else { return };
    if let Some(font) = embedded {
        let fitted = font.fit_text(text, FONT_SIZE, (geom.col_ws[ci] - 4.0).max(4.0));
        let _ = writeln!(out, "BT /F1 8 Tf 1 0 0 1 {x_text} {baseline} Tm {} Tj ET", font.encode_hex(&fitted));
        return;
    }
    let ascii = text.is_ascii();
    if !ascii { *has_non_ascii = true; }
    let total_chars = if ascii { text.len() } else { text.chars().count() };
    let truncated = total_chars > *max_chars;
    let take = if truncated { max_chars.saturating_sub(3) } else { total_chars };
    let _ = write!(out, "BT {font_name} 8 Tf 1 0 0 1 {x_text} {baseline} Tm (");
    if ascii && text[..take].bytes().all(|b| (0x20..=0x7e).contains(&b) && !matches!(b, b'(' | b')' | b'\\')) {
        out.push_str(&text[..take]);
    } else {
        for ch in text.chars().take(take) {
            match ch {
                '(' => out.push_str("\\("),
                ')' => out.push_str("\\)"),
                '\\' => out.push_str("\\\\"),
                '\r' | '\n' | '\t' => out.push(' '),
                c if (' '..='~').contains(&c) => out.push(c),
                _ => out.push('?'),
            }
        }
    }
    if truncated { out.push_str("..."); }
    out.push_str(") Tj ET\n");
}

// Private PDF page-header initializer sharing page buffers and embedded font state.
#[allow(clippy::too_many_arguments)]
fn begin_page(
    page: &mut String,
    y: &mut f32,
    geom: &PageGeom,
    header_rows: &[Vec<String>],
    embedded: Option<&EmbeddedPdfFont>,
    bb: &mut String,
    yb: &mut String,
    non_ascii: &mut bool,
) {
    page.push_str("0.5 w\n");
    *y = geom.top;
    for cells in header_rows {
        bb.clear(); yb.clear();
        let _ = write!(bb, "{:.1}", *y - ROW_H + 4.0);
        let _ = write!(yb, "{:.1}", *y);
        for (ci, text) in cells.iter().enumerate() {
            draw_cell(page, geom, ci, bb, "/F2", text, embedded, non_ascii);
        }
        let _ = writeln!(page, "{} {yb} m {} {yb} l S", geom.x_first, geom.x_last);
        *y -= ROW_H;
    }
}

fn end_page(page: &mut String, geom: &PageGeom, bottom: f32) {
    let right = PAGE_W - MARGIN;
    let _ = writeln!(page, "{MARGIN:.1} {:.1} m {right:.1} {:.1} l {right:.1} {bottom:.1} l {MARGIN:.1} {bottom:.1} l h S", geom.top, geom.top);
    let _ = writeln!(page, "{MARGIN:.1} {:.1} m {right:.1} {:.1} l S", geom.top - geom.header_h, geom.top - geom.header_h);
    for x in geom.xs.iter().skip(1).take(geom.columns.len().saturating_sub(1)) {
        let _ = writeln!(page, "{x:.1} {:.1} m {x:.1} {bottom:.1} l S", geom.top);
    }
}

struct PdfRowWriter<'a> {
    page: &'a mut String,
    geom: &'a PageGeom,
    bb: &'a str,
    embedded: Option<&'a EmbeddedPdfFont>,
    non_ascii: &'a mut bool,
}
impl PdfRowWriter<'_> {
    fn cell(&mut self, ci: usize, text: &str) {
        draw_cell(self.page, self.geom, ci, self.bb, "/F1", text, self.embedded, self.non_ascii);
    }
}

fn render_pages(
    geom: &PageGeom,
    header_rows: &[Vec<String>],
    embedded: Option<&EmbeddedPdfFont>,
    mut visit_rows: impl FnMut(&mut dyn FnMut(&mut dyn FnMut(&mut PdfRowWriter<'_>))),
) -> (Vec<String>, bool) {
    let (mut pages, mut page, mut y, mut rows_on_page, mut non_ascii) = (Vec::new(), String::new(), geom.top, 0usize, false);
    let (mut bb, mut yb) = (String::with_capacity(12), String::with_capacity(12));
    begin_page(&mut page, &mut y, geom, header_rows, embedded, &mut bb, &mut yb, &mut non_ascii);
    visit_rows(&mut |emit_cells| {
        if rows_on_page >= geom.per_page {
            end_page(&mut page, geom, y);
            pages.push(std::mem::take(&mut page));
            begin_page(&mut page, &mut y, geom, header_rows, embedded, &mut bb, &mut yb, &mut non_ascii);
            rows_on_page = 0;
        }
        bb.clear(); yb.clear();
        let _ = write!(bb, "{:.1}", y - ROW_H + 4.0);
        let _ = write!(yb, "{:.1}", y);
        let mut rw = PdfRowWriter { page: &mut page, geom, bb: &bb, embedded, non_ascii: &mut non_ascii };
        emit_cells(&mut rw);
        let _ = writeln!(page, "{} {yb} m {} {yb} l S", geom.x_first, geom.x_last);
        y -= ROW_H;
        rows_on_page += 1;
    });
    end_page(&mut page, geom, y);
    pages.push(page);
    (pages, non_ascii)
}

fn write_pdf_obj(out: &mut Vec<u8>, offsets: &mut [usize], id: usize, body: &[u8]) {
    offsets[id] = out.len();
    let _ = writeln!(out, "{id} 0 obj");
    out.extend_from_slice(body);
    out.extend_from_slice(b"\nendobj\n");
}

fn assemble_pdf_core(pages: &[String], font: Option<&EmbeddedPdfFont>) -> Vec<u8> {
    let n = pages.len().max(1);
    let page_start = if font.is_some() { 8usize } else { 5usize };
    let stream_start = page_start + n;
    let total = stream_start + n - 1;
    let cap = pages.iter().map(String::len).sum::<usize>() + font.map_or(0, |f| f.subset_ttf.len()) + total * 96 + 1024;
    let mut out = Vec::with_capacity(cap);
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize; total + 1];
    let kids = (0..n).map(|i| format!("{} 0 R", page_start + i)).collect::<Vec<_>>().join(" ");
    write_pdf_obj(&mut out, &mut offsets, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    write_pdf_obj(&mut out, &mut offsets, 2, format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>").as_bytes());
    let font_res = if let Some(f) = font {
        let [b0, b1, b2, b3] = f.bbox_1000;
        write_pdf_obj(&mut out, &mut offsets, 3, format!("<< /Type /Font /Subtype /Type0 /BaseFont /{} /Encoding /Identity-H /DescendantFonts [4 0 R] /ToUnicode 7 0 R >>", f.base_font_name).as_bytes());
        write_pdf_obj(&mut out, &mut offsets, 4, format!("<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor 5 0 R /DW {} /W {} /CIDToGIDMap /Identity >>", f.base_font_name, f.default_width_1000, f.widths_pdf_array()).as_bytes());
        write_pdf_obj(&mut out, &mut offsets, 5, format!("<< /Type /FontDescriptor /FontName /{} /Flags 32 /FontBBox [{b0} {b1} {b2} {b3}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 6 0 R >>", f.base_font_name, f.ascent_1000, f.descent_1000, f.cap_height_1000).as_bytes());
        offsets[6] = out.len();
        let _ = write!(out, "6 0 obj\n<< /Length {} /Length1 {} >>\nstream\n", f.subset_ttf.len(), f.subset_ttf.len());
        out.extend_from_slice(&f.subset_ttf);
        out.extend_from_slice(b"\nendstream\nendobj\n");
        let cmap = f.to_unicode_cmap();
        offsets[7] = out.len();
        let _ = write!(out, "7 0 obj\n<< /Length {} >>\nstream\n", cmap.len());
        out.extend_from_slice(cmap.as_bytes());
        out.extend_from_slice(b"endstream\nendobj\n");
        "/F1 3 0 R /F2 3 0 R"
    } else {
        write_pdf_obj(&mut out, &mut offsets, 3, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
        write_pdf_obj(&mut out, &mut offsets, 4, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>");
        "/F1 3 0 R /F2 4 0 R"
    };
    for i in 0..n {
        let body = format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << {font_res} >> >> /Contents {} 0 R >>", stream_start + i);
        write_pdf_obj(&mut out, &mut offsets, page_start + i, body.as_bytes());
    }
    for i in 0..n {
        let content = pages.get(i).map(String::as_str).unwrap_or("");
        offsets[stream_start + i] = out.len();
        let _ = write!(out, "{} 0 obj\n<< /Length {} >>\nstream\n", stream_start + i, content.len());
        out.extend_from_slice(content.as_bytes());
        out.extend_from_slice(b"endstream\nendobj\n");
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", total + 1);
    for off in offsets.iter().skip(1) { let _ = writeln!(out, "{off:010} 00000 n "); }
    let _ = write!(out, "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n", total + 1);
    out
}

pub(in crate::data_grid) fn assemble_pdf(pages: &[String]) -> Vec<u8> {
    assemble_pdf_core(pages, None)
}

/// Builds a complete PDF document honoring `opts`.
pub(crate) fn build_pdf_with_options<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    opts: &GridPdfExportOptions,
) -> GridPdfExportResult {
    let col_count = shared.columns.len();
    if col_count == 0 {
        return GridPdfExportResult { bytes: assemble_pdf(&[]), font_fallback_ascii: false };
    }
    let mut header_rows = Vec::new();
    if opts.include_group_headers && !shared.column_groups.is_empty() {
        let idxs: Vec<usize> = (0..col_count).collect();
        header_rows.extend(build_group_header_rows(shared, &idxs));
    }
    if opts.include_headers { header_rows.push(column_titles(shared)); }
    let widths: Vec<f32> = shared.columns.iter().map(|c| c.width).collect();
    let geom = PageGeom::new(&widths, header_rows.len());
    let work_cells = display_work_cells(shared);

    // Fast single-pass ASCII path: zero intermediate row matrix for large ASCII tables.
    let (pages, has_non_ascii) = render_pages(&geom, &header_rows, None, |emit_row| {
        with_text_cache(shared, work_cells, |cache| {
            visit_display_rows(shared, |item, orig_idx| {
                emit_row(&mut |rw| {
                    for (ci, col) in shared.columns.iter().enumerate() {
                        let text = effective_cell_text(shared, state, cache, &col.def, item, orig_idx, ci);
                        rw.cell(ci, &text);
                    }
                });
            });
        });
    });
    if !has_non_ascii || matches!(opts.font, GridPdfFont::AsciiOnly) {
        return GridPdfExportResult { bytes: assemble_pdf_core(&pages, None), font_fallback_ascii: has_non_ascii };
    }

    let mut used_chars = BTreeSet::from(['.']);
    for r in &header_rows { for c in r { used_chars.extend(c.chars()); } }
    let mut data_rows = Vec::new();
    with_text_cache(shared, work_cells, |cache| {
        visit_display_rows(shared, |item, orig_idx| {
            let mut vals = Vec::with_capacity(col_count);
            for (ci, col) in shared.columns.iter().enumerate() {
                let text = effective_cell_text(shared, state, cache, &col.def, item, orig_idx, ci);
                used_chars.extend(text.chars());
                vals.push(text.into_owned());
            }
            data_rows.push(vals);
        });
    });
    let Some(embedded) = resolve_and_subset_pdf_font(&opts.font, &used_chars) else {
        return GridPdfExportResult { bytes: assemble_pdf_core(&pages, None), font_fallback_ascii: true };
    };
    let (emb_pages, _) = render_pages(&geom, &header_rows, Some(&embedded), |emit_row| {
        for r in &data_rows {
            emit_row(&mut |rw| { for (ci, text) in r.iter().enumerate() { rw.cell(ci, text); } });
        }
    });
    GridPdfExportResult { bytes: assemble_pdf_core(&emb_pages, Some(&embedded)), font_fallback_ascii: false }
}

pub(crate) fn build_pdf<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    include_group_headers: bool,
    include_headers: bool,
) -> Vec<u8> {
    build_pdf_with_options(shared, state, &GridPdfExportOptions { include_headers, include_group_headers, font: shared.pdf_font.clone() }).bytes
}
