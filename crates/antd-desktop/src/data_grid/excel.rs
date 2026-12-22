//! Minimal OpenXML `.xlsx` workbook writer for AG Grid Enterprise Excel Export parity.
//! Writes a valid stored (uncompressed) ZIP containing workbook, styles, and one worksheet with
//! inline strings and numeric cells, optionally including column-group and leaf header rows.

use std::fmt::Write as _;

use super::group_headers::build_group_header_rows;
use super::{GridShared, GridStoreState};

fn push_xml_escaped(out: &mut String, text: &str) {
    if !text
        .bytes()
        .any(|b| matches!(b, b'&' | b'<' | b'>' | b'"' | b'\'' | 0..=0x1f))
    {
        out.push_str(text);
        return;
    }
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => out.push(' '),
            c => out.push(c),
        }
    }
}

fn col_letters(mut index: usize) -> String {
    let mut chars = Vec::new();
    loop {
        chars.push((b'A' + (index % 26) as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    chars.iter().rev().collect()
}

fn push_usize_dec(out: &mut String, mut n: usize) {
    if n == 0 {
        out.push('0');
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 20usize;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    if let Ok(s) = std::str::from_utf8(&buf[i..]) {
        out.push_str(s);
    }
}

fn push_row_begin(xml: &mut String, row_1: usize) {
    xml.push_str("<row r=\"");
    push_usize_dec(xml, row_1);
    xml.push_str("\">");
}

fn write_text_cell(xml: &mut String, col: &str, row_1: usize, text: &str, style: u8) {
    xml.push_str("<c r=\"");
    xml.push_str(col);
    push_usize_dec(xml, row_1);
    xml.push_str("\" s=\"");
    push_usize_dec(xml, style as usize);
    xml.push_str("\" t=\"inlineStr\"><is><t xml:space=\"preserve\">");
    push_xml_escaped(xml, text);
    xml.push_str("</t></is></c>");
}

fn write_value_cell(
    xml: &mut String,
    col: &str,
    row_1: usize,
    text: &str,
    numeric: bool,
    style: u8,
) {
    if numeric && let Ok(v) = text.trim().parse::<f64>() && v.is_finite() {
        xml.push_str("<c r=\"");
        xml.push_str(col);
        push_usize_dec(xml, row_1);
        xml.push_str("\" s=\"");
        push_usize_dec(xml, style as usize);
        xml.push_str("\"><v>");
        let _ = write!(xml, "{v}");
        xml.push_str("</v></c>");
        return;
    }
    if !text.is_empty() {
        write_text_cell(xml, col, row_1, text, style);
    }
}

fn build_sheet_xml<T: 'static>(
    shared: &GridShared<T>,
    _state: &GridStoreState,
    include_group_headers: bool,
    include_headers: bool,
) -> String {
    let col_count = shared.columns.len();
    let col_indices: Vec<usize> = (0..col_count).collect();
    let letters: Vec<String> = (0..col_count).map(col_letters).collect();
    let estimated = 1024usize.saturating_add(
        shared
            .display
            .len()
            .saturating_mul(col_count.max(1).saturating_mul(32)),
    );
    let mut xml = String::with_capacity(estimated);
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>");
    xml.push_str("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">");
    xml.push_str("<sheetViews><sheetView workbookViewId=\"0\"/></sheetViews>");
    xml.push_str("<sheetFormatPr defaultRowHeight=\"15\"/>");
    xml.push_str("<cols>");
    for (idx, col) in shared.columns.iter().enumerate() {
        let width = (col.width / 7.2).clamp(8.0, 60.0);
        let _ = write!(
            xml,
            "<col min=\"{}\" max=\"{}\" width=\"{width:.1}\" customWidth=\"1\"/>",
            idx + 1,
            idx + 1
        );
    }
    xml.push_str("</cols><sheetData>");

    let mut row_1 = 1usize;
    if include_group_headers && !shared.column_groups.is_empty() {
        for header_row in build_group_header_rows(shared, &col_indices) {
            push_row_begin(&mut xml, row_1);
            for (ci, t) in header_row.iter().enumerate() {
                if let Some(letter) = letters.get(ci)
                    && !t.is_empty()
                {
                    write_text_cell(&mut xml, letter, row_1, t, 1);
                }
            }
            xml.push_str("</row>");
            row_1 += 1;
        }
    }
    if include_headers {
        push_row_begin(&mut xml, row_1);
        for (ci, col) in shared.columns.iter().enumerate() {
            let title = super::export_data::column_title(col);
            write_text_cell(&mut xml, &letters[ci], row_1, &title, 1);
        }
        xml.push_str("</row>");
        row_1 += 1;
    }
    let work_cells = super::export_data::display_work_cells(shared);
    super::export_data::with_text_cache(shared, work_cells, |cache| {
        super::export_data::visit_display_rows(shared, |item, orig_idx| {
            push_row_begin(&mut xml, row_1);
            for (ci, col) in shared.columns.iter().enumerate() {
                let text =
                    super::export_data::cached_cell_text(cache, &col.def, item, orig_idx, ci);
                write_value_cell(
                    &mut xml,
                    &letters[ci],
                    row_1,
                    &text,
                    col.def.numeric,
                    0,
                );
            }
            xml.push_str("</row>");
            row_1 += 1;
        });
    });
    xml.push_str("</sheetData></worksheet>");
    xml
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;

const WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#;

const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#;

const fn crc32_tables() -> [[u32; 256]; 4] {
    let mut tables = [[0u32; 256]; 4];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut bit = 0;
        while bit < 8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            bit += 1;
        }
        tables[0][i] = c;
        i += 1;
    }
    let mut k = 1usize;
    while k < 4 {
        let mut i = 0usize;
        while i < 256 {
            let prev = tables[k - 1][i];
            tables[k][i] = (prev >> 8) ^ tables[0][(prev & 0xFF) as usize];
            i += 1;
        }
        k += 1;
    }
    tables
}

const CRC32_TABLES: [[u32; 256]; 4] = crc32_tables();

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    let mut chunks = data.chunks_exact(4);
    for chunk in &mut chunks {
        let bytes: [u8; 4] = chunk.try_into().unwrap_or([0; 4]);
        let word = u32::from_le_bytes(bytes) ^ crc;
        crc = CRC32_TABLES[3][(word & 0xFF) as usize]
            ^ CRC32_TABLES[2][((word >> 8) & 0xFF) as usize]
            ^ CRC32_TABLES[1][((word >> 16) & 0xFF) as usize]
            ^ CRC32_TABLES[0][((word >> 24) & 0xFF) as usize];
    }
    for &b in chunks.remainder() {
        crc = CRC32_TABLES[0][((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

fn push_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// Builds a stored (method 0) PKZIP archive from `(name, bytes)` entries.
pub(crate) fn build_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = out.len() as u32;
        let crc = crc32(data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        let flags = 0x0800u16; // UTF-8 names
        let (dtime, ddate) = (0u16, 0x0021u16);
        out.extend_from_slice(b"PK\x03\x04");
        push_u16(&mut out, 20);
        push_u16(&mut out, flags);
        push_u16(&mut out, 0);
        push_u16(&mut out, dtime);
        push_u16(&mut out, ddate);
        push_u32(&mut out, crc);
        push_u32(&mut out, size);
        push_u32(&mut out, size);
        push_u16(&mut out, name_bytes.len() as u16);
        push_u16(&mut out, 0);
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        central.extend_from_slice(b"PK\x01\x02");
        push_u16(&mut central, 20);
        push_u16(&mut central, 20);
        push_u16(&mut central, flags);
        push_u16(&mut central, 0);
        push_u16(&mut central, dtime);
        push_u16(&mut central, ddate);
        push_u32(&mut central, crc);
        push_u32(&mut central, size);
        push_u32(&mut central, size);
        push_u16(&mut central, name_bytes.len() as u16);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u16(&mut central, 0);
        push_u32(&mut central, 0);
        push_u32(&mut central, offset);
        central.extend_from_slice(name_bytes);
    }
    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    out.extend_from_slice(&central);
    out.extend_from_slice(b"PK\x05\x06");
    push_u16(&mut out, 0);
    push_u16(&mut out, 0);
    push_u16(&mut out, entries.len() as u16);
    push_u16(&mut out, entries.len() as u16);
    push_u32(&mut out, central_size);
    push_u32(&mut out, central_offset);
    push_u16(&mut out, 0);
    out
}

/// Builds a complete `.xlsx` workbook for the grid's currently displayed rows/columns.
pub(crate) fn build_xlsx<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    include_group_headers: bool,
    include_headers: bool,
) -> Vec<u8> {
    let sheet = build_sheet_xml(shared, state, include_group_headers, include_headers);
    let entries: Vec<(&str, Vec<u8>)> = vec![
        ("[Content_Types].xml", CONTENT_TYPES.as_bytes().to_vec()),
        ("_rels/.rels", ROOT_RELS.as_bytes().to_vec()),
        ("xl/workbook.xml", WORKBOOK.as_bytes().to_vec()),
        ("xl/_rels/workbook.xml.rels", WORKBOOK_RELS.as_bytes().to_vec()),
        ("xl/styles.xml", STYLES.as_bytes().to_vec()),
        ("xl/worksheets/sheet1.xml", sheet.into_bytes()),
    ];
    build_zip(&entries)
}
