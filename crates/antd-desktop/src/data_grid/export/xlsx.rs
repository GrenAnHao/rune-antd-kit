//! Minimal OpenXML `.xlsx` workbook writer for VirtualDataGrid spreadsheet export.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use crate::data_grid::export::data::{column_title, column_titles, display_work_cells, effective_cell_text, visit_display_rows, with_text_cache};
use crate::data_grid::view::group_headers::build_group_header_rows;
use crate::data_grid::{GridShared, GridStoreState};

const XML_HDR: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const RELS_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const MAIN_NS: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const CT_SHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const CT_CMT: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.comments+xml";
const CT_TBL: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";
const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFF0F4F8"/></patternFill></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="0" xfId="0" applyFont="1" applyFill="1"/><xf numFmtId="2" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles></styleSheet>"#;

#[derive(Clone, Debug)]
pub struct GridXlsxExportOptions {
    pub include_headers: bool,
    pub include_group_headers: bool,
    pub include_formulas: bool,
    pub include_notes: bool,
    pub include_details: bool,
    pub sheet_name: String,
    pub auto_filter: bool,
    pub as_table: bool,
    pub column_widths: Option<Vec<f32>>,
}
impl Default for GridXlsxExportOptions {
    fn default() -> Self {
        Self {
            include_headers: true,
            include_group_headers: true,
            include_formulas: true,
            include_notes: true,
            include_details: false,
            sheet_name: "Sheet1".into(),
            auto_filter: false,
            as_table: false,
            column_widths: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct GridXlsxSheet { pub name: String, pub headers: Vec<String>, pub rows: Vec<Vec<String>>, pub formulas: HashMap<(usize, usize), String>, pub notes: HashMap<(usize, usize), String> }

fn push_xml_escaped(out: &mut String, text: &str) {
    if !text.bytes().any(|b| matches!(b, b'&' | b'<' | b'>' | b'"' | b'\'' | 0..=0x1f)) { out.push_str(text); return; }
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"), '<' => out.push_str("&lt;"), '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"), '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => out.push(' '), c => out.push(c),
        }
    }
}
fn col_letters(mut index: usize) -> String {
    let mut chars = Vec::new();
    loop { chars.push((b'A' + (index % 26) as u8) as char); if index < 26 { break; } index = index / 26 - 1; }
    chars.into_iter().rev().collect()
}
fn push_usize_dec(out: &mut String, mut n: usize) {
    if n == 0 { out.push('0'); return; }
    let (mut buf, mut i) = ([0u8; 20], 20usize);
    while n > 0 { i -= 1; buf[i] = b'0' + (n % 10) as u8; n /= 10; }
    if let Ok(s) = std::str::from_utf8(&buf[i..]) { out.push_str(s); }
}
fn write_row_begin(xml: &mut String, row_1: usize) { xml.push_str("<row r=\""); push_usize_dec(xml, row_1); xml.push_str("\">"); }
fn write_cell_ref(xml: &mut String, col: &str, row_1: usize, style: u8) { xml.push_str("<c r=\""); xml.push_str(col); push_usize_dec(xml, row_1); xml.push_str("\" s=\""); push_usize_dec(xml, style as usize); xml.push('"'); }
fn write_text_cell(xml: &mut String, col: &str, row_1: usize, text: &str, style: u8) { write_cell_ref(xml, col, row_1, style); xml.push_str(" t=\"inlineStr\"><is><t xml:space=\"preserve\">"); push_xml_escaped(xml, text); xml.push_str("</t></is></c>"); }
fn write_num_cell(xml: &mut String, col: &str, row_1: usize, v: f64, style: u8) { write_cell_ref(xml, col, row_1, style); let _ = write!(xml, "><v>{v}</v></c>"); }

fn is_plain_sheet_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() || t.starts_with('+') { return None; }
    let u = t.strip_prefix('-').unwrap_or(t);
    if u.len() > 1 && u.starts_with('0') && u.as_bytes()[1].is_ascii_digit() { return None; }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn shift_formula_rows(formula: &str, row_offset: usize) -> String {
    if row_offset == 0 { return formula.to_owned(); }
    let (chars, mut out, mut i, mut in_q) = (formula.chars().collect::<Vec<_>>(), String::with_capacity(formula.len() + 8), 0usize, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '"' { in_q = !in_q; out.push(c); i += 1; continue; }
        if in_q { out.push(c); i += 1; continue; }
        let prev_ident = i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_');
        if !prev_ident && (c == '$' || c.is_ascii_alphabetic()) {
            let start = i; if chars[i] == '$' { i += 1; }
            let cs = i; while i < chars.len() && chars[i].is_ascii_alphabetic() { i += 1; }
            let has_col = i > cs;
            let abs_row = has_col && chars.get(i) == Some(&'$') && { i += 1; true };
            let rs = i; while i < chars.len() && chars[i].is_ascii_digit() { i += 1; }
            let next_ident = chars.get(i).is_some_and(|&n| n.is_ascii_alphanumeric() || n == '_' || n == '(');
            if has_col && i > rs && !next_ident && let Ok(r) = chars[rs..i].iter().collect::<String>().parse::<usize>() && r > 0 {
                out.extend(&chars[start..rs]);
                if abs_row { out.extend(&chars[rs..i]); } else { push_usize_dec(&mut out, r + row_offset); }
                continue;
            }
            out.extend(&chars[start..i]); continue;
        }
        out.push(c); i += 1;
    }
    out
}

fn sanitize_sheet_name(raw: &str, fallback_num: usize, used: &mut HashSet<String>) -> String {
    let cleaned: String = raw.trim().chars().map(|c| if matches!(c, '\\' | '/' | '?' | '*' | '[' | ']' | ':') { '_' } else { c }).collect();
    let trimmed = cleaned.trim_matches('\'').trim();
    let base: String = if trimmed.is_empty() { format!("Sheet{fallback_num}") } else { trimmed.chars().take(31).collect() };
    let (mut cand, mut suffix) = (base.clone(), 2usize);
    while used.contains(&cand.to_lowercase()) {
        let tag = format!(" ({suffix})");
        cand = format!("{}{tag}", base.chars().take(31usize.saturating_sub(tag.chars().count())).collect::<String>());
        suffix += 1;
    }
    used.insert(cand.to_lowercase());
    cand
}

fn sheet_xml_header(xml: &mut String, col_widths: Option<&[f32]>) {
    xml.push_str(XML_HDR);
    let _ = write!(xml, "<worksheet xmlns=\"{MAIN_NS}\" xmlns:r=\"{DOC_REL}\"><sheetViews><sheetView workbookViewId=\"0\"/></sheetViews><sheetFormatPr defaultRowHeight=\"15\"/>");
    if let Some(widths) = col_widths && !widths.is_empty() {
        xml.push_str("<cols>");
        for (idx, w) in widths.iter().enumerate() { let _ = write!(xml, "<col min=\"{}\" max=\"{}\" width=\"{:.1}\" customWidth=\"1\"/>", idx + 1, idx + 1, (w / 7.2).clamp(8.0, 60.0)); }
        xml.push_str("</cols>");
    }
    xml.push_str("<sheetData>");
}

fn build_table_xml(table_id: usize, ref_range: &str, headers: &[String]) -> String {
    let mut xml = format!("{XML_HDR}<table xmlns=\"{MAIN_NS}\" id=\"{table_id}\" name=\"Table{table_id}\" displayName=\"Table{table_id}\" ref=\"{ref_range}\" totalsRowShown=\"0\"><autoFilter ref=\"{ref_range}\"/><tableColumns count=\"{}\">", headers.len().max(1));
    if headers.is_empty() {
        xml.push_str("<tableColumn id=\"1\" name=\"Column1\"/>");
    } else {
        for (i, h) in headers.iter().enumerate() {
            let _ = write!(xml, "<tableColumn id=\"{}\" name=\"", i + 1);
            let safe = if h.trim().is_empty() { format!("Column{}", i + 1) } else { h.clone() };
            push_xml_escaped(&mut xml, &safe);
            xml.push_str("\"/>");
        }
    }
    xml.push_str("</tableColumns><tableStyleInfo name=\"TableStyleMedium2\" showFirstColumn=\"0\" showLastColumn=\"0\" showRowStripes=\"1\" showColumnStripes=\"0\"/></table>");
    xml
}

fn wrap_workbook_zip(sheet_specs: Vec<(String, String, Option<String>)>) -> Vec<u8> {
    wrap_workbook_zip_with_tables(sheet_specs.into_iter().map(|(n, s, c)| (n, s, c, None)).collect())
}

type ZipSheetSpec = (String, String, Option<String>, Option<String>);
type ZipDynamicEntries = Vec<(String, Vec<u8>)>;

fn wrap_workbook_zip_with_tables(sheet_specs: Vec<ZipSheetSpec>) -> Vec<u8> {
    let mut ct = format!("{XML_HDR}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>");
    let (mut wb, mut wb_rels) = (format!("{XML_HDR}<workbook xmlns=\"{MAIN_NS}\" xmlns:r=\"{DOC_REL}\"><sheets>"), format!("{XML_HDR}<Relationships xmlns=\"{RELS_NS}\">"));
    let (mut dynamic, mut used_names, count): (ZipDynamicEntries, HashSet<String>, usize) = (Vec::with_capacity(sheet_specs.len() * 3), HashSet::new(), sheet_specs.len());
    for (idx, (raw_name, sheet_xml, comments_xml, table_xml)) in sheet_specs.into_iter().enumerate() {
        let (snum, name, mut safe) = (idx + 1, sanitize_sheet_name(&raw_name, idx + 1, &mut used_names), String::new());
        push_xml_escaped(&mut safe, &name);
        let _ = write!(ct, "<Override PartName=\"/xl/worksheets/sheet{snum}.xml\" ContentType=\"{CT_SHEET}\"/>");
        let _ = write!(wb, "<sheet name=\"{safe}\" sheetId=\"{snum}\" r:id=\"rId{snum}\"/>");
        let _ = write!(wb_rels, "<Relationship Id=\"rId{snum}\" Type=\"{DOC_REL}/worksheet\" Target=\"worksheets/sheet{snum}.xml\"/>");
        dynamic.push((format!("xl/worksheets/sheet{snum}.xml"), sheet_xml.into_bytes()));
        let mut rel_entries = String::new();
        if let Some(cxml) = comments_xml {
            let _ = write!(ct, "<Override PartName=\"/xl/comments{snum}.xml\" ContentType=\"{CT_CMT}\"/>");
            dynamic.push((format!("xl/comments{snum}.xml"), cxml.into_bytes()));
            let _ = write!(rel_entries, "<Relationship Id=\"rId1\" Type=\"{DOC_REL}/comments\" Target=\"../comments{snum}.xml\"/>");
        }
        if let Some(txml) = table_xml {
            let _ = write!(ct, "<Override PartName=\"/xl/tables/table{snum}.xml\" ContentType=\"{CT_TBL}\"/>");
            dynamic.push((format!("xl/tables/table{snum}.xml"), txml.into_bytes()));
            let _ = write!(rel_entries, "<Relationship Id=\"rIdT1\" Type=\"{DOC_REL}/table\" Target=\"../tables/table{snum}.xml\"/>");
        }
        if !rel_entries.is_empty() {
            dynamic.push((format!("xl/worksheets/_rels/sheet{snum}.xml.rels"), format!("{XML_HDR}<Relationships xmlns=\"{RELS_NS}\">{rel_entries}</Relationships>").into_bytes()));
        }
    }
    let _ = write!(wb_rels, "<Relationship Id=\"rId{}\" Type=\"{DOC_REL}/styles\" Target=\"styles.xml\"/></Relationships>", count + 1);
    ct.push_str("</Types>"); wb.push_str("</sheets></workbook>");
    let root_rels = format!("{XML_HDR}<Relationships xmlns=\"{RELS_NS}\"><Relationship Id=\"rId1\" Type=\"{DOC_REL}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>");
    let mut all: Vec<(&str, Vec<u8>)> = vec![("[Content_Types].xml", ct.into_bytes()), ("_rels/.rels", root_rels.into_bytes()), ("xl/workbook.xml", wb.into_bytes()), ("xl/_rels/workbook.xml.rels", wb_rels.into_bytes()), ("xl/styles.xml", STYLES.as_bytes().to_vec())];
    for (name, bytes) in &dynamic { all.push((name.as_str(), bytes.clone())); }
    build_zip(&all)
}

fn build_comments_xml(notes: &HashMap<(usize, usize), String>, header_offset: usize) -> Option<String> {
    if notes.is_empty() { return None; }
    let (mut cxml, mut sorted) = (format!("{XML_HDR}<comments xmlns=\"{MAIN_NS}\"><authors><author>Grid</author></authors><commentList>"), notes.iter().collect::<Vec<_>>());
    sorted.sort_by_key(|&(k, _)| *k);
    for (&(ri, ci), body) in sorted {
        let _ = write!(cxml, "<comment ref=\"{}{}\" authorId=\"0\"><text><t xml:space=\"preserve\">", col_letters(ci), ri + 1 + header_offset);
        push_xml_escaped(&mut cxml, body); cxml.push_str("</t></text></comment>");
    }
    cxml.push_str("</commentList></comments>"); Some(cxml)
}

fn build_sheet_xml_stream<T: 'static>(
    shared: &GridShared<T>,
    state: &GridStoreState,
    opts: &GridXlsxExportOptions,
) -> (String, Option<String>) {
    let col_count = shared.columns.len();
    let letters: Vec<String> = (0..col_count).map(col_letters).collect();
    let widths = opts.column_widths.clone().unwrap_or_else(|| shared.columns.iter().map(|c| c.width).collect());
    let mut xml = String::with_capacity(1024usize.saturating_add(shared.display.len().saturating_mul(col_count.max(1).saturating_mul(32))));
    sheet_xml_header(&mut xml, Some(&widths));
    let mut row_1 = 1usize;
    if opts.include_group_headers && !shared.column_groups.is_empty() {
        for hr in build_group_header_rows(shared, &(0..col_count).collect::<Vec<_>>()) {
            write_row_begin(&mut xml, row_1);
            for (ci, t) in hr.iter().enumerate() { if !t.is_empty() && let Some(l) = letters.get(ci) { write_text_cell(&mut xml, l, row_1, t, 1); } }
            xml.push_str("</row>"); row_1 += 1;
        }
    }
    let header_row_1 = row_1;
    let headers: Vec<String> = shared.columns.iter().map(column_title).collect();
    if opts.include_headers {
        write_row_begin(&mut xml, row_1);
        for (ci, title) in headers.iter().enumerate() { write_text_cell(&mut xml, &letters[ci], row_1, title, 1); }
        xml.push_str("</row>"); row_1 += 1;
    }
    with_text_cache(shared, display_work_cells(shared), |cache| visit_display_rows(shared, |item, orig_idx| {
        write_row_begin(&mut xml, row_1);
        for (ci, col) in shared.columns.iter().enumerate() {
            let text = effective_cell_text(shared, state, cache, &col.def, item, orig_idx, ci);
            if col.def.numeric && let Some(v) = is_plain_sheet_number(&text) { write_num_cell(&mut xml, &letters[ci], row_1, v, 0); }
            else if !text.is_empty() { write_text_cell(&mut xml, &letters[ci], row_1, &text, 0); }
        }
        xml.push_str("</row>"); row_1 += 1;
    }));
    xml.push_str("</sheetData>");
    let last_row = row_1.saturating_sub(1).max(header_row_1);
    let mut table_xml = None;
    if col_count > 0 && (opts.auto_filter || opts.as_table) {
        let ref_range = format!("A{header_row_1}:{}{last_row}", letters[col_count - 1]);
        if opts.auto_filter || opts.as_table {
            let _ = write!(xml, "<autoFilter ref=\"{ref_range}\"/>");
        }
        if opts.as_table {
            xml.push_str("<tableParts count=\"1\"><tablePart r:id=\"rIdT1\"/></tableParts>");
            table_xml = Some(build_table_xml(1, &ref_range, &headers));
        }
    }
    xml.push_str("</worksheet>");
    (xml, table_xml)
}

pub fn export_xlsx_multi_sheet(sheets: &[GridXlsxSheet]) -> Vec<u8> {
    let fallback = [GridXlsxSheet { name: "Sheet1".into(), ..Default::default() }];
    let specs = (if sheets.is_empty() { &fallback[..] } else { sheets }).iter().map(|sheet| {
        let (mut xml, mut row_1, header_offset) = (String::new(), 1usize, usize::from(!sheet.headers.is_empty()));
        sheet_xml_header(&mut xml, None);
        if !sheet.headers.is_empty() {
            write_row_begin(&mut xml, row_1);
            for (ci, h) in sheet.headers.iter().enumerate() { write_text_cell(&mut xml, &col_letters(ci), row_1, h, 1); }
            xml.push_str("</row>"); row_1 += 1;
        }
        for (ri, r) in sheet.rows.iter().enumerate() {
            write_row_begin(&mut xml, row_1);
            for (ci, val) in r.iter().enumerate() {
                let col = col_letters(ci);
                if let Some(formula) = sheet.formulas.get(&(ri, ci)) {
                    write_cell_ref(&mut xml, &col, row_1, 2); xml.push_str("><f>");
                    push_xml_escaped(&mut xml, &shift_formula_rows(formula.trim().strip_prefix('=').unwrap_or(formula.trim()), header_offset)); xml.push_str("</f></c>");
                } else if let Some(num) = is_plain_sheet_number(val) { write_num_cell(&mut xml, &col, row_1, num, 2); }
                else if !val.is_empty() { write_text_cell(&mut xml, &col, row_1, val, 0); }
            }
            xml.push_str("</row>"); row_1 += 1;
        }
        xml.push_str("</sheetData></worksheet>");
        (sheet.name.clone(), xml, build_comments_xml(&sheet.notes, header_offset))
    }).collect();
    wrap_workbook_zip(specs)
}

pub(crate) fn build_xlsx_with_options<T: 'static>(shared: &GridShared<T>, state: &GridStoreState, opts: &GridXlsxExportOptions) -> Vec<u8> {
    let (has_f, has_n, has_d) = (opts.include_formulas && !state.cell_formulas.is_empty(), opts.include_notes && !shared.notes.borrow().is_empty(), opts.include_details && !state.expanded_detail.is_empty());
    if !has_f && !has_n && !has_d {
        let (sheet_xml, table_xml) = build_sheet_xml_stream(shared, state, opts);
        return wrap_workbook_zip_with_tables(vec![(opts.sheet_name.clone(), sheet_xml, None, table_xml)]);
    }
    let (headers, mut rows_out, mut formulas, mut notes, notes_map) = (if opts.include_headers { column_titles(shared) } else { Vec::new() }, Vec::new(), HashMap::new(), HashMap::new(), shared.notes.borrow());
    visit_display_rows(shared, |item, orig_idx| {
        let (ri, rid, mut vals) = (rows_out.len(), shared.row_key_at(orig_idx, Some(item)).unwrap_or_else(|| orig_idx.to_string()), Vec::with_capacity(shared.columns.len()));
        for (ci, col) in shared.columns.iter().enumerate() {
            if has_f && let Some(f) = state.cell_formulas.get(&(orig_idx, col.def.id.clone())) { formulas.insert((ri, ci), f.clone()); }
            if has_n && let Some(n) = notes_map.get(&rid).and_then(|m| m.get(&col.def.id)) && !n.text.is_empty() { notes.insert((ri, ci), n.text.clone()); }
            vals.push(effective_cell_text(shared, state, None, &col.def, item, orig_idx, ci).into_owned());
        }
        rows_out.push(vals);
        if has_d && state.expanded_detail.contains(&rid) { let mut dr = vec![String::new(); shared.columns.len()]; if let Some(first) = dr.first_mut() { *first = format!("[Detail: {rid}]"); } rows_out.push(dr); }
    });
    let sheet = GridXlsxSheet { name: opts.sheet_name.clone(), headers, rows: rows_out, formulas, notes };
    let (mut xml, mut row_1, header_offset) = (String::new(), 1usize, usize::from(!sheet.headers.is_empty()));
    let widths = opts.column_widths.clone().unwrap_or_else(|| shared.columns.iter().map(|c| c.width).collect());
    sheet_xml_header(&mut xml, Some(&widths));
    if !sheet.headers.is_empty() {
        write_row_begin(&mut xml, row_1);
        for (ci, h) in sheet.headers.iter().enumerate() { write_text_cell(&mut xml, &col_letters(ci), row_1, h, 1); }
        xml.push_str("</row>"); row_1 += 1;
    }
    for (ri, r) in sheet.rows.iter().enumerate() {
        write_row_begin(&mut xml, row_1);
        for (ci, val) in r.iter().enumerate() {
            let col = col_letters(ci);
            if let Some(formula) = sheet.formulas.get(&(ri, ci)) {
                write_cell_ref(&mut xml, &col, row_1, 2); xml.push_str("><f>");
                push_xml_escaped(&mut xml, &shift_formula_rows(formula.trim().strip_prefix('=').unwrap_or(formula.trim()), header_offset)); xml.push_str("</f></c>");
            } else if let Some(num) = is_plain_sheet_number(val) { write_num_cell(&mut xml, &col, row_1, num, 2); }
            else if !val.is_empty() { write_text_cell(&mut xml, &col, row_1, val, 0); }
        }
        xml.push_str("</row>"); row_1 += 1;
    }
    xml.push_str("</sheetData>");
    let mut table_xml = None;
    let col_count = shared.columns.len();
    if col_count > 0 && (opts.auto_filter || opts.as_table) {
        let last_row = row_1.saturating_sub(1).max(1);
        let ref_range = format!("A1:{}{last_row}", col_letters(col_count - 1));
        let _ = write!(xml, "<autoFilter ref=\"{ref_range}\"/>");
        if opts.as_table {
            xml.push_str("<tableParts count=\"1\"><tablePart r:id=\"rIdT1\"/></tableParts>");
            table_xml = Some(build_table_xml(1, &ref_range, &sheet.headers));
        }
    }
    xml.push_str("</worksheet>");
    wrap_workbook_zip_with_tables(vec![(sheet.name, xml, build_comments_xml(&sheet.notes, header_offset), table_xml)])
}

const fn crc32_tables() -> [[u32; 256]; 4] {
    let (mut t, mut i) = ([[0u32; 256]; 4], 0usize);
    while i < 256 { let (mut c, mut b) = (i as u32, 0); while b < 8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; b += 1; } t[0][i] = c; i += 1; }
    let mut k = 1usize;
    while k < 4 { let mut j = 0usize; while j < 256 { let p = t[k - 1][j]; t[k][j] = (p >> 8) ^ t[0][(p & 0xFF) as usize]; j += 1; } k += 1; }
    t
}
const CRC32_TABLES: [[u32; 256]; 4] = crc32_tables();
fn crc32(data: &[u8]) -> u32 {
    let (mut crc, (chunks, remainder)) = (0xFFFF_FFFFu32, data.as_chunks::<4>());
    for &ch in chunks {
        let w = u32::from_le_bytes(ch) ^ crc;
        crc = CRC32_TABLES[3][(w & 0xFF) as usize] ^ CRC32_TABLES[2][((w >> 8) & 0xFF) as usize] ^ CRC32_TABLES[1][((w >> 16) & 0xFF) as usize] ^ CRC32_TABLES[0][((w >> 24) & 0xFF) as usize];
    }
    for &b in remainder { crc = CRC32_TABLES[0][((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8); }
    crc ^ 0xFFFF_FFFF
}
fn push_u16(out: &mut Vec<u8>, v: u16) { out.extend_from_slice(&v.to_le_bytes()); }
fn push_u32(out: &mut Vec<u8>, v: u32) { out.extend_from_slice(&v.to_le_bytes()); }

pub(crate) fn build_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let (off, crc, sz, nb) = (out.len() as u32, crc32(data), data.len() as u32, name.as_bytes());
        out.extend_from_slice(b"PK\x03\x04"); for v in [20u16, 0x0800, 0, 0, 0x0021] { push_u16(&mut out, v); }
        for v in [crc, sz, sz] { push_u32(&mut out, v); } for v in [nb.len() as u16, 0] { push_u16(&mut out, v); }
        out.extend_from_slice(nb); out.extend_from_slice(data);
        central.extend_from_slice(b"PK\x01\x02"); for v in [20u16, 20, 0x0800, 0, 0, 0x0021] { push_u16(&mut central, v); }
        for v in [crc, sz, sz] { push_u32(&mut central, v); } for v in [nb.len() as u16, 0, 0, 0, 0] { push_u16(&mut central, v); }
        for v in [0u32, off] { push_u32(&mut central, v); } central.extend_from_slice(nb);
    }
    let (coff, csz) = (out.len() as u32, central.len() as u32);
    out.extend_from_slice(&central); out.extend_from_slice(b"PK\x05\x06");
    for v in [0u16, 0, entries.len() as u16, entries.len() as u16] { push_u16(&mut out, v); }
    for v in [csz, coff] { push_u32(&mut out, v); } push_u16(&mut out, 0); out
}
