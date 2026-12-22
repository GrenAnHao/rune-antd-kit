//! Minimal PDF 1.4 table writer for AG Grid Enterprise PDF Export parity. Emits a valid
//! multi-page landscape document using built-in Helvetica fonts, repeating optional column-group
//! and leaf headers on every page and truncating text to fit resolved column widths.

use std::fmt::Write as _;
use std::io::Write as _;

use super::group_headers::build_group_header_rows;
use super::{GridShared, GridStoreState};

const PAGE_W: f32 = 842.0;
const PAGE_H: f32 = 595.0;
const MARGIN: f32 = 24.0;
const ROW_H: f32 = 14.0;
const FONT_SIZE: f32 = 8.0;

fn push_pdf_escaped(out: &mut String, ch: char) {
    match ch {
        '(' => out.push_str("\\("),
        ')' => out.push_str("\\)"),
        '\\' => out.push_str("\\\\"),
        '\r' | '\n' | '\t' => out.push(' '),
        c if (' '..='~').contains(&c) => out.push(c),
        _ => out.push('?'),
    }
}

struct PageGeometry {
    columns: Vec<(String, usize)>,
    x_first: String,
    x_last: String,
}

fn draw_cell(
    out: &mut String,
    x_text: &str,
    max_chars: usize,
    baseline_text: &str,
    font: &str,
    text: &str,
) {
    if text.is_empty() {
        return;
    }
    let ascii = text.is_ascii();
    let total_chars = if ascii { text.len() } else { text.chars().count() };
    let truncated = total_chars > max_chars;
    let take_chars = if truncated {
        max_chars.saturating_sub(3)
    } else {
        total_chars
    };
    out.push_str("BT ");
    out.push_str(font);
    out.push_str(" 8 Tf 1 0 0 1 ");
    out.push_str(x_text);
    out.push(' ');
    out.push_str(baseline_text);
    out.push_str(" Tm (");
    if ascii {
        let slice = &text[..take_chars];
        if slice
            .bytes()
            .all(|b| (0x20..=0x7e).contains(&b) && !matches!(b, b'(' | b')' | b'\\'))
        {
            out.push_str(slice);
        } else {
            for ch in slice.chars() {
                push_pdf_escaped(out, ch);
            }
        }
    } else {
        for ch in text.chars().take(take_chars) {
            push_pdf_escaped(out, ch);
        }
    }
    if truncated {
        out.push_str("...");
    }
    out.push_str(") Tj ET\n");
}

fn finish_row(out: &mut String, geom: &PageGeometry, y: &mut f32, y_text: &str) {
    out.push_str(&geom.x_first);
    out.push(' ');
    out.push_str(y_text);
    out.push_str(" m ");
    out.push_str(&geom.x_last);
    out.push(' ');
    out.push_str(y_text);
    out.push_str(" l S\n");
    *y -= ROW_H;
}

fn format_row_coords(baseline_buf: &mut String, y_buf: &mut String, y: f32) {
    baseline_buf.clear();
    y_buf.clear();
    let _ = write!(baseline_buf, "{:.1}", y - ROW_H + 4.0);
    let _ = write!(y_buf, "{:.1}", y);
}
fn draw_row_slice(
    out: &mut String,
    geom: &PageGeometry,
    y: &mut f32,
    cells: &[String],
    header: bool,
    baseline_buf: &mut String,
    y_buf: &mut String,
) {
    format_row_coords(baseline_buf, y_buf, *y);
    let font = if header { "/F2" } else { "/F1" };
    for (i, text) in cells.iter().enumerate() {
        let Some((x_text, max_chars)) = geom.columns.get(i) else {
            break;
        };
        draw_cell(out, x_text, *max_chars, baseline_buf, font, text);
    }
    finish_row(out, geom, y, y_buf);
}

fn draw_data_row<T: 'static>(
    out: &mut String,
    geom: &PageGeometry,
    y: &mut f32,
    shared: &GridShared<T>,
    item: &T,
    orig_idx: usize,
    cache: Option<&super::search_cache::SearchTextCache>,
    baseline_buf: &mut String,
    y_buf: &mut String,
) {
    format_row_coords(baseline_buf, y_buf, *y);
    for (ci, col) in shared.columns.iter().enumerate() {
        let Some((x_text, max_chars)) = geom.columns.get(ci) else {
            break;
        };
        let text = super::export_data::cached_cell_text(cache, &col.def, item, orig_idx, ci);
        draw_cell(out, x_text, *max_chars, baseline_buf, "/F1", &text);
    }
    finish_row(out, geom, y, y_buf);
}

fn begin_page(
    page: &mut String,
    y: &mut f32,
    geom: &PageGeometry,
    header_rows: &[Vec<String>],
    top: f32,
    baseline_buf: &mut String,
    y_buf: &mut String,
) {
    page.push_str("0.5 w\n");
    *y = top;
    for cells in header_rows {
        draw_row_slice(page, geom, y, cells, true, baseline_buf, y_buf);
    }
}

fn end_page(
    page: &mut String,
    xs: &[f32],
    table_bottom: f32,
    top: f32,
    header_h: f32,
    col_count: usize,
) {
    let right = PAGE_W - MARGIN;
    let _ = write!(
        page,
        "{MARGIN:.1} {top:.1} m {right:.1} {top:.1} l {right:.1} {table_bottom:.1} l {MARGIN:.1} {table_bottom:.1} l h S\n"
    );
    let _ = write!(
        page,
        "{:.1} {} m {:.1} {} l S\n",
        MARGIN,
        top - header_h,
        PAGE_W - MARGIN,
        top - header_h
    );
    for x in xs.iter().skip(1).take(col_count.saturating_sub(1)) {
        let _ = write!(
            page,
            "{x:.1} {top:.1} m {x:.1} {table_bottom:.1} l S\n"
        );
    }
}

fn build_pages<T: 'static>(
    shared: &GridShared<T>,
    _state: &GridStoreState,
    include_group_headers: bool,
    include_headers: bool,
) -> Vec<String> {
    let col_count = shared.columns.len();
    if col_count == 0 {
        return Vec::new();
    }
    let mut header_rows: Vec<Vec<String>> = Vec::new();
    if include_group_headers && !shared.column_groups.is_empty() {
        let indices: Vec<usize> = (0..col_count).collect();
        for row in build_group_header_rows(shared, &indices) {
            header_rows.push(row);
        }
    }
    if include_headers {
        header_rows.push(super::export_data::column_titles(shared));
    }

    let avail_w = PAGE_W - 2.0 * MARGIN;
    let total_w: f32 = shared.columns.iter().map(|c| c.width.max(1.0)).sum();
    let mut xs = Vec::with_capacity(col_count + 1);
    let mut acc = MARGIN;
    xs.push(acc);
    for c in &shared.columns {
        acc += avail_w * (c.width.max(1.0) / total_w);
        xs.push(acc);
    }

    let header_h = header_rows.len() as f32 * ROW_H;
    let body_h = (PAGE_H - 2.0 * MARGIN - header_h - 4.0).max(ROW_H);
    let per_page = (body_h / ROW_H).floor().max(1.0) as usize;
    let top = PAGE_H - MARGIN;
    let geom = PageGeometry {
        columns: (0..col_count)
            .map(|i| {
                let width = xs[i + 1] - xs[i];
                let max_chars = ((width - 4.0).max(4.0) / (FONT_SIZE * 0.52)).floor() as usize;
                (format!("{:.1}", xs[i] + 2.0), max_chars)
            })
            .collect(),
        x_first: format!("{:.1}", xs.first().copied().unwrap_or(MARGIN)),
        x_last: format!("{:.1}", xs.last().copied().unwrap_or(PAGE_W - MARGIN)),
    };
    let mut baseline_buf = String::with_capacity(12);
    let mut y_buf = String::with_capacity(12);

    let mut pages: Vec<String> = Vec::new();
    let mut page = String::new();
    let mut y = 0.0f32;
    let mut rows_on_page = 0usize;
    begin_page(
        &mut page,
        &mut y,
        &geom,
        &header_rows,
        top,
        &mut baseline_buf,
        &mut y_buf,
    );

    let work_cells = super::export_data::display_work_cells(shared);
    super::export_data::with_text_cache(shared, work_cells, |cache| {
        super::export_data::visit_display_rows(shared, |item, orig_idx| {
            if rows_on_page >= per_page {
                end_page(&mut page, &xs, y, top, header_h, col_count);
                pages.push(std::mem::take(&mut page));
                begin_page(
                    &mut page,
                    &mut y,
                    &geom,
                    &header_rows,
                    top,
                    &mut baseline_buf,
                    &mut y_buf,
                );
                rows_on_page = 0;
            }
            draw_data_row(
                &mut page,
                &geom,
                &mut y,
                shared,
                item,
                orig_idx,
                cache,
                &mut baseline_buf,
                &mut y_buf,
            );
            rows_on_page += 1;
        });
    });
    end_page(&mut page, &xs, y, top, header_h, col_count);
    pages.push(page);
    pages
}

fn write_pdf_obj(out: &mut Vec<u8>, offsets: &mut [usize], id: usize, body: &[u8]) {
    offsets[id] = out.len();
    let _ = write!(out, "{id} 0 obj\n");
    out.extend_from_slice(body);
    out.extend_from_slice(b"\nendobj\n");
}

pub(super) fn assemble_pdf(pages: &[String]) -> Vec<u8> {
    let n = pages.len().max(1);
    let page_start = 5usize;
    let stream_start = page_start + n;
    let total_objects = stream_start + n - 1;
    let content_bytes: usize = pages.iter().map(String::len).sum();
    let mut out = Vec::with_capacity(content_bytes + total_objects * 96 + 1024);
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize; total_objects + 1];

    let mut kids = String::with_capacity(n * 9);
    for i in 0..n {
        if i > 0 {
            kids.push(' ');
        }
        let _ = write!(kids, "{} 0 R", page_start + i);
    }
    let pages_body = format!("<< /Type /Pages /Kids [{kids}] /Count {n} >>");
    write_pdf_obj(&mut out, &mut offsets, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    write_pdf_obj(&mut out, &mut offsets, 2, pages_body.as_bytes());
    write_pdf_obj(
        &mut out,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );
    write_pdf_obj(
        &mut out,
        &mut offsets,
        4,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>",
    );
    for i in 0..n {
        let page_id = page_start + i;
        let stream_id = stream_start + i;
        let body = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {stream_id} 0 R >>"
        );
        write_pdf_obj(&mut out, &mut offsets, page_id, body.as_bytes());
    }
    for i in 0..n {
        let stream_id = stream_start + i;
        let content = pages.get(i).map(String::as_str).unwrap_or("");
        offsets[stream_id] = out.len();
        let _ = write!(out, "{stream_id} 0 obj\n<< /Length {} >>\nstream\n", content.len());
        out.extend_from_slice(content.as_bytes());
        out.extend_from_slice(b"endstream\nendobj\n");
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", total_objects + 1);
    for off in offsets.iter().skip(1) {
        let _ = write!(out, "{off:010} 00000 n \n");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        total_objects + 1
    );
    out
}

/// Builds a complete PDF document for the grid's currently displayed rows/columns.
pub(crate) fn build_pdf<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    include_group_headers: bool,
    include_headers: bool,
) -> Vec<u8> {
    let pages = build_pages(shared, state, include_group_headers, include_headers);
    assemble_pdf(&pages)
}
