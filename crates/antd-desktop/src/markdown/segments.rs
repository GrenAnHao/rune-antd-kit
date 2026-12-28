//! Fence-aware Markdown preprocessor & segmenter extracting footnotes, inline citations,
//! CommonMark link reference definitions, GFM & custom `[!TAG]` Alerts, registered HTML/XML
//! block tags (`<details>`, `<antThinking>`, `<antArtifact>`, ...), GFM tables, and fence info
//! string metadata (`title="..."` / `filename="..."` / `file="..."`).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::MarkdownAlertKind;

/// Extracted footnote definition (`[^label]: text`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FootnoteDef {
    pub(crate) index: usize,
    pub(crate) label: String,
    pub(crate) text: String,
}

/// Metadata parsed from a fenced code opening line (` ```rust title="src/lib.rs" `).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FenceInfoMeta {
    pub(crate) lang: String,
    pub(crate) raw_info: String,
    pub(crate) title: Option<String>,
}

/// Separate ordinal lists matching `rune-kit-core`'s `next_source` and `next_diff` counters.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ExtractedFenceInfos {
    pub(crate) source_infos: Vec<FenceInfoMeta>,
    pub(crate) diff_infos: Vec<FenceInfoMeta>,
}

/// Options controlling [`segment_document`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct SegmentConfig<'a> {
    pub(crate) cite_count: usize,
    pub(crate) enable_alerts: bool,
    pub(crate) allow_custom_alerts: bool,
    pub(crate) custom_tags: &'a BTreeSet<String>,
    pub(crate) enable_details: bool,
    pub(crate) enable_footnotes: bool,
}

/// Top-level segment produced by [`segment_document`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DocSegment {
    Markdown(String),
    Alert {
        kind_tag: String,
        kind: Option<MarkdownAlertKind>,
        title: Option<String>,
        body: String,
    },
    Tag {
        tag: String,
        attrs: BTreeMap<String, String>,
        summary: Option<String>,
        body: String,
        unclosed: bool,
    },
    Table {
        raw: String,
        tsv: String,
    },
}

/// Result of preprocessing a raw Markdown document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SegmentedDoc {
    pub(crate) segments: Vec<DocSegment>,
    pub(crate) footnotes: Vec<FootnoteDef>,
    pub(crate) ref_defs_block: String,
}

/// Tracks an active CommonMark fenced code block opener (3+ backticks or tildes).
#[derive(Clone, Copy, Debug)]
struct FenceState {
    ch: u8,
    len: usize,
}

fn parse_fence_open_with_info(line: &str) -> Option<(FenceState, &str)> {
    let bytes = line.as_bytes();
    let mut lead = 0usize;
    while lead < bytes.len() && lead < 3 && bytes[lead] == b' ' {
        lead += 1;
    }
    let ch = *bytes.get(lead)?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let mut len = 0usize;
    while lead + len < bytes.len() && bytes[lead + len] == ch {
        len += 1;
    }
    if len < 3 {
        return None;
    }
    let info = line[lead + len..].trim();
    // Backtick fence info string cannot contain backticks per CommonMark.
    if ch == b'`' && info.contains('`') {
        return None;
    }
    Some((FenceState { ch, len }, info))
}

fn parse_fence_open(line: &str) -> Option<FenceState> {
    parse_fence_open_with_info(line).map(|(st, _)| st)
}

fn is_fence_close(line: &str, open: FenceState) -> bool {
    let bytes = line.as_bytes();
    let mut lead = 0usize;
    while lead < bytes.len() && lead < 3 && bytes[lead] == b' ' {
        lead += 1;
    }
    let mut len = 0usize;
    while lead + len < bytes.len() && bytes[lead + len] == open.ch {
        len += 1;
    }
    if len < open.len {
        return false;
    }
    line[lead + len..]
        .bytes()
        .all(|b| b == b' ' || b == b'\t' || b == b'\r')
}

/// Parses `title="..."` / `filename="..."` / `file="..."` from a fence info string.
pub(crate) fn parse_fence_title(info: &str) -> Option<String> {
    let trimmed = info.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut rest = trimmed;
    // Skip the language token (first whitespace-delimited word).
    {
        let ws = rest.find(|c: char| c.is_ascii_whitespace())?;
        rest = rest[ws..].trim_start();
    }
    let attrs = parse_attrs(rest);
    for key in ["title", "filename", "file"] {
        if let Some(val) = attrs.get(key) {
            let v = val.trim();
            if !v.is_empty() {
                return Some(v.to_owned());
            }
        }
    }
    None
}

/// Scans `md_src` (outside nested fences) and extracts fence metadata separated into
/// `source_infos` (regular code, mermaid, math, custom fences) and `diff_infos` (`diff` / `patch`),
/// matching `rune-kit-core`'s exact `next_source` / `next_diff` counters.
pub(crate) fn extract_fence_infos(md_src: &str) -> ExtractedFenceInfos {
    let mut out = ExtractedFenceInfos::default();
    let mut fence: Option<FenceState> = None;
    for line in md_src.lines() {
        if let Some(open) = fence {
            if is_fence_close(line, open) {
                fence = None;
            }
            continue;
        }
        // Handle fenced code blocks inside blockquotes/lists by stripping up to leading `> ` prefixes.
        let stripped = strip_quote_prefixes(line);
        if let Some((open, info)) = parse_fence_open_with_info(stripped) {
            fence = Some(open);
            let lang = info
                .split_ascii_whitespace()
                .next()
                .unwrap_or("")
                .to_owned();
            let meta = FenceInfoMeta {
                title: parse_fence_title(info),
                raw_info: info.to_owned(),
                lang: lang.clone(),
            };
            if lang.eq_ignore_ascii_case("diff") || lang.eq_ignore_ascii_case("patch") {
                out.diff_infos.push(meta);
            } else {
                out.source_infos.push(meta);
            }
        }
    }
    out
}

fn strip_quote_prefixes(mut line: &str) -> &str {
    loop {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() <= 3
            && let Some(after) = trimmed.strip_prefix('>')
        {
            line = after.strip_prefix(' ').unwrap_or(after);
            continue;
        }
        return line;
    }
}

/// Parses a top-level footnote definition header `[^label]: rest`.
fn parse_footnote_def(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("[^")?;
    let end = rest.find("]:")?;
    let label = &rest[..end];
    if label.is_empty() || label.bytes().any(|b| b == b']' || b == b'\n' || b == b'\r') {
        return None;
    }
    Some((label, rest[end + 2..].trim_start()))
}

/// Detects a top-level CommonMark link reference definition line `[label]: destination`
/// (excluding `[^footnote]:`). Returns `true` if `line` starts a valid definition.
fn is_link_ref_def_start(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut lead = 0usize;
    while lead < bytes.len() && lead < 3 && bytes[lead] == b' ' {
        lead += 1;
    }
    let trimmed = &line[lead..];
    let Some(rest) = trimmed.strip_prefix('[') else {
        return false;
    };
    if rest.starts_with('^') {
        return false;
    }
    let mut i = 0usize;
    let rbytes = rest.as_bytes();
    while i < rbytes.len() {
        if rbytes[i] == b'\\' && i + 1 < rbytes.len() {
            i += 2;
            continue;
        }
        if rbytes[i] == b'[' {
            return false;
        }
        if rbytes[i] == b']' {
            break;
        }
        i += 1;
    }
    if i == 0 || i >= rbytes.len() || rbytes[i] != b']' {
        return false;
    }
    let label = &rest[..i];
    if label.trim().is_empty() {
        return false;
    }
    let Some(after_colon) = rest[i + 1..].strip_prefix(':') else {
        return false;
    };
    let dest = after_colon.trim_start();
    if dest.is_empty() {
        return false;
    }
    // CommonMark destination has no unescaped control chars; simple check covers valid refs.
    if dest.starts_with('<') {
        dest.contains('>')
    } else {
        true
    }
}

fn is_link_ref_title_continuation(line: &str) -> bool {
    let t = line.trim();
    (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
        || (t.starts_with('(') && t.ends_with(')') && t.len() >= 2)
}

/// Parses a GFM Alert (`> [!NOTE]`) or custom `[!TAG]` opening line when `allow_custom` is true.
fn parse_alert_header(
    line: &str,
    enable_std: bool,
    allow_custom: bool,
) -> Option<(String, Option<MarkdownAlertKind>, Option<String>)> {
    if !enable_std && !allow_custom {
        return None;
    }
    let after_gt = strip_one_quote_prefix(line)?;
    let trimmed = after_gt.trim_start();
    let rest = trimmed.strip_prefix("[!")?;
    let close = rest.find(']')?;
    let raw_tag = &rest[..close];
    if raw_tag.is_empty()
        || !raw_tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return None;
    }
    let kind_tag = raw_tag.to_ascii_uppercase();
    let kind = match kind_tag.as_str() {
        "NOTE" => Some(MarkdownAlertKind::Note),
        "TIP" => Some(MarkdownAlertKind::Tip),
        "IMPORTANT" => Some(MarkdownAlertKind::Important),
        "WARNING" => Some(MarkdownAlertKind::Warning),
        "CAUTION" => Some(MarkdownAlertKind::Caution),
        _ => None,
    };
    if kind.is_some() && !enable_std && !allow_custom {
        return None;
    }
    if kind.is_none() && !allow_custom {
        return None;
    }
    let tail = rest[close + 1..].trim();
    let title = (!tail.is_empty()).then(|| tail.to_owned());
    Some((kind_tag, kind, title))
}

fn strip_one_quote_prefix(line: &str) -> Option<&str> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let after = trimmed.strip_prefix('>')?;
    Some(after.strip_prefix(' ').unwrap_or(after))
}

/// Parses HTML/XML-style attributes (`key="val"`, `key='val'`, `key=val`, boolean `open`).
pub(crate) fn parse_attrs(mut s: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    while !s.is_empty() {
        s = s.trim_start();
        if s.is_empty() {
            break;
        }
        let key_len = s
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/' || c == '>')
            .unwrap_or(s.len());
        if key_len == 0 {
            let mut chars = s.chars();
            let _ = chars.next();
            s = chars.as_str();
            continue;
        }
        let key = s[..key_len].to_ascii_lowercase();
        s = s[key_len..].trim_start();
        if let Some(after_eq) = s.strip_prefix('=') {
            let val_src = after_eq.trim_start();
            if let Some(q) = val_src.chars().next().filter(|&c| c == '"' || c == '\'') {
                let rest = &val_src[q.len_utf8()..];
                if let Some(end) = rest.find(q) {
                    map.insert(key, rest[..end].to_owned());
                    s = &rest[end + q.len_utf8()..];
                } else {
                    map.insert(key, rest.to_owned());
                    break;
                }
            } else {
                let vlen = val_src
                    .find(|c: char| c.is_ascii_whitespace() || c == '>')
                    .unwrap_or(val_src.len());
                map.insert(key, val_src[..vlen].to_owned());
                s = &val_src[vlen..];
            }
        } else {
            map.insert(key, "true".to_owned());
        }
    }
    map
}

/// Finds the closing `>` of an opening tag starting after `<tagName`, ignoring `>` inside quotes.
fn find_tag_end(s: &str) -> Option<(usize, bool)> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'"' || b == b'\'' {
            quote = Some(b);
        } else if b == b'>' {
            let self_closing = i > 0 && bytes[i - 1] == b'/';
            return Some((i, self_closing));
        }
        i += 1;
    }
    None
}

/// Parses an opening HTML/XML tag matching one of `active_tags` (ASCII case-insensitive).
/// Returns `(tag_lower, attrs, self_closing, inline_rest_after_tag)`.
fn parse_opening_tag<'a>(
    line: &'a str,
    active_tags: &BTreeSet<String>,
) -> Option<(String, BTreeMap<String, String>, bool, &'a str)> {
    if active_tags.is_empty() {
        return None;
    }
    let trimmed = line.trim_start();
    let after_lt = trimmed.strip_prefix('<')?;
    let first = after_lt.as_bytes().first().copied()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let name_len = after_lt
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(after_lt.len());
    let tag_lower = after_lt[..name_len].to_ascii_lowercase();
    if !active_tags.contains(&tag_lower) {
        return None;
    }
    let after_name = &after_lt[name_len..];
    // Tag name must be followed by whitespace, `>`, or `/`.
    let next_ch = after_name.chars().next()?;
    if !next_ch.is_ascii_whitespace() && next_ch != '>' && next_ch != '/' {
        return None;
    }
    let (gt_idx, self_closing) = find_tag_end(after_name)?;
    let attr_end = if self_closing { gt_idx - 1 } else { gt_idx };
    let attrs = parse_attrs(&after_name[..attr_end]);
    let rest = after_name[gt_idx + 1..].trim_start();
    Some((tag_lower, attrs, self_closing, rest))
}

fn find_closing_tag(s: &str, tag_lower: &str) -> Option<(usize, usize)> {
    let needle = format!("</{tag_lower}");
    let nb = needle.as_bytes();
    let hb = s.as_bytes();
    if hb.len() < nb.len() + 1 {
        return None;
    }
    let mut start = 0usize;
    while start + nb.len() <= hb.len() {
        let rel = hb[start..]
            .windows(nb.len())
            .position(|w| w.eq_ignore_ascii_case(nb))?;
        let pos = start + rel;
        let after = &s[pos + nb.len()..];
        let trimmed = after.trim_start();
        if let Some(ws_gt) = trimmed.strip_prefix('>') {
            let _ = ws_gt;
            let consumed = (after.len() - trimmed.len()) + 1;
            return Some((pos, pos + nb.len() + consumed));
        }
        start = pos + 1;
    }
    None
}

fn is_closing_tag_line(line: &str, tag_lower: &str) -> bool {
    let trimmed = line.trim();
    find_closing_tag(trimmed, tag_lower).is_some_and(|(start, _)| start == 0)
}

fn extract_inline_summary(s: &str) -> Option<(String, &str)> {
    let trimmed = s.trim_start();
    if trimmed.len() < 8 || !trimmed[..8].eq_ignore_ascii_case("<summary") {
        return None;
    }
    let after = &trimmed[8..];
    let gt = after.find('>')?;
    let content = &after[gt + 1..];
    let (close_pos, close_end) = find_closing_tag(content, "summary")?;
    let title = content[..close_pos].trim().to_owned();
    let rest = content[close_end..].trim_start();
    Some((title, rest))
}

fn is_table_delimiter_row(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.contains('-') || !trimmed.contains('|') {
        return false;
    }
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut saw_cell = false;
    for cell in inner.split('|') {
        let c = cell.trim();
        if c.is_empty() {
            return false;
        }
        let c = c.strip_prefix(':').unwrap_or(c);
        let c = c.strip_suffix(':').unwrap_or(c);
        if c.is_empty() || !c.bytes().all(|b| b == b'-') {
            return false;
        }
        saw_cell = true;
    }
    saw_cell
}

fn is_table_row_line(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty() && trimmed.contains('|')
}

/// Converts a raw GFM pipe table into TSV (skipping the delimiter row) for clipboard copy.
pub(crate) fn extract_table_tsv(raw: &str) -> String {
    let mut rows = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        if idx == 1 && is_table_delimiter_row(line) {
            continue;
        }
        let cells = split_pipe_row(line);
        if !cells.is_empty() {
            rows.push(cells.join("\t"));
        }
    }
    rows.join("\n")
}

fn split_pipe_row(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let trimmed = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let trimmed = if !trimmed.ends_with("\\|") {
        trimmed.strip_suffix('|').unwrap_or(trimmed)
    } else {
        trimmed
    };
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'|') {
            chars.next();
            cur.push('|');
        } else if ch == '|' {
            cells.push(cur.trim().to_owned());
            cur.clear();
        } else {
            cur.push(ch);
        }
    }
    cells.push(cur.trim().to_owned());
    cells
}

/// Appends top-level CommonMark link reference definitions to `src` when `src` contains `'['`.
pub(crate) fn with_ref_defs(src: &str, ref_defs_block: &str) -> String {
    if ref_defs_block.is_empty() || !src.contains('[') {
        return src.to_owned();
    }
    format!("{src}\n\n{ref_defs_block}")
}

/// Rewrites inline `[^label]` footnote markers and standalone `[n]` citation markers outside
/// inline code spans into internal Markdown anchor links (`#__md_fn_{i}` / `#__md_cite_{n}`).
pub(crate) fn rewrite_inline_refs(
    line: &str,
    fn_map: &HashMap<&str, usize>,
    cite_count: usize,
) -> String {
    if (fn_map.is_empty() && cite_count == 0) || !line.contains('[') {
        return line.to_owned();
    }
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 16);
    let mut i = 0usize;
    let mut in_code_ticks = 0usize;

    while i < len {
        let b = bytes[i];
        if b == b'`' {
            let mut run = 0usize;
            while i + run < len && bytes[i + run] == b'`' {
                run += 1;
            }
            if in_code_ticks == 0 {
                in_code_ticks = run;
            } else if in_code_ticks == run {
                in_code_ticks = 0;
            }
            out.push_str(&line[i..i + run]);
            i += run;
            continue;
        }
        if in_code_ticks > 0 {
            let ch = line[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        if b == b'\\' && i + 1 < len {
            let ch = line[i + 1..].chars().next().unwrap();
            out.push('\\');
            out.push(ch);
            i += 1 + ch.len_utf8();
            continue;
        }
        if b == b'[' {
            let prev = (i > 0).then(|| bytes[i - 1]);
            let is_image_or_ref = matches!(prev, Some(b'!'));
            if !is_image_or_ref
                && let Some(rel_close) = line[i + 1..].find(']')
            {
                let close = i + 1 + rel_close;
                let inner = &line[i + 1..close];
                let next = bytes.get(close + 1).copied();
                let link_like = matches!(next, Some(b'(' | b':' | b'['));

                if !link_like
                    && let Some(label) = inner.strip_prefix('^')
                    && let Some(&idx) = fn_map.get(label)
                {
                    out.push('[');
                    out.push_str(&idx.to_string());
                    out.push_str("](#__md_fn_");
                    out.push_str(&idx.to_string());
                    out.push(')');
                    i = close + 1;
                    continue;
                }
                if !link_like
                    && cite_count > 0
                    && prev != Some(b']')
                    && !inner.is_empty()
                    && inner.bytes().all(|c| c.is_ascii_digit())
                    && let Ok(n) = inner.parse::<usize>()
                    && n >= 1
                    && n <= cite_count
                {
                    out.push('[');
                    out.push_str(inner);
                    out.push_str("](#__md_cite_");
                    out.push_str(inner);
                    out.push(')');
                    i = close + 1;
                    continue;
                }
            }
        }
        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Preprocesses and segments `src` while leaving fenced code/Mermaid blocks intact.
pub(crate) fn segment_document(src: &str, cfg: SegmentConfig<'_>) -> SegmentedDoc {
    let raw_lines: Vec<&str> = src.lines().collect();

    // Pass 1: collect footnote definitions and top-level CommonMark link reference definitions
    // outside fenced code blocks so cross-segment `[text][ref]` links stay intact.
    let mut footnotes: Vec<FootnoteDef> = Vec::new();
    let mut fn_map: HashMap<String, usize> = HashMap::new();
    let mut ref_defs: Vec<String> = Vec::new();
    let mut body_lines: Vec<&str> = Vec::with_capacity(raw_lines.len());

    {
        let mut fence: Option<FenceState> = None;
        let mut i = 0usize;
        while i < raw_lines.len() {
            let line = raw_lines[i];
            if let Some(open) = fence {
                body_lines.push(line);
                if is_fence_close(line, open) {
                    fence = None;
                }
                i += 1;
                continue;
            }
            if let Some(open) = parse_fence_open(line) {
                fence = Some(open);
                body_lines.push(line);
                i += 1;
                continue;
            }
            if cfg.enable_footnotes
                && let Some((label, first_text)) = parse_footnote_def(line)
            {
                let mut text = first_text.to_owned();
                i += 1;
                while i < raw_lines.len() {
                    let next = raw_lines[i];
                    if next.starts_with("  ") || next.starts_with('\t') {
                        if !text.is_empty() {
                            text.push(' ');
                        }
                        text.push_str(next.trim());
                        i += 1;
                    } else if next.trim().is_empty()
                        && i + 1 < raw_lines.len()
                        && (raw_lines[i + 1].starts_with("  ") || raw_lines[i + 1].starts_with('\t'))
                    {
                        i += 1;
                    } else {
                        break;
                    }
                }
                if !fn_map.contains_key(label) {
                    let index = footnotes.len() + 1;
                    fn_map.insert(label.to_owned(), index);
                    footnotes.push(FootnoteDef {
                        index,
                        label: label.to_owned(),
                        text,
                    });
                }
                continue;
            }
            if is_link_ref_def_start(line) {
                ref_defs.push(line.to_owned());
                i += 1;
                if i < raw_lines.len() && is_link_ref_title_continuation(raw_lines[i]) {
                    ref_defs.push(raw_lines[i].to_owned());
                    i += 1;
                }
                continue;
            }
            body_lines.push(line);
            i += 1;
        }
    }

    let ref_defs_block = ref_defs.join("\n");
    let fn_lookup: HashMap<&str, usize> = fn_map.iter().map(|(k, &v)| (k.as_str(), v)).collect();

    let mut active_tags: BTreeSet<String> = cfg.custom_tags.clone();
    if cfg.enable_details {
        active_tags.insert("details".to_owned());
    }

    // Pass 2: split body lines into segments.
    let mut segments: Vec<DocSegment> = Vec::new();
    let mut md_buf: Vec<String> = Vec::new();
    let flush_md = |buf: &mut Vec<String>, out: &mut Vec<DocSegment>| {
        if !buf.is_empty() {
            let joined = buf.join("\n");
            if !joined.trim().is_empty() {
                out.push(DocSegment::Markdown(with_ref_defs(&joined, &ref_defs_block)));
            }
            buf.clear();
        }
    };

    let mut fence: Option<FenceState> = None;
    let mut i = 0usize;
    while i < body_lines.len() {
        let line = body_lines[i];

        if let Some(open) = fence {
            md_buf.push(line.to_owned());
            if is_fence_close(line, open) {
                fence = None;
            }
            i += 1;
            continue;
        }
        if let Some(open) = parse_fence_open(line) {
            fence = Some(open);
            md_buf.push(line.to_owned());
            i += 1;
            continue;
        }

        // GFM Alert (`> [!NOTE]` .. `> [!CAUTION]`) or custom `[!TAG]` callout.
        if let Some((kind_tag, kind, title)) =
            parse_alert_header(line, cfg.enable_alerts, cfg.allow_custom_alerts)
        {
            flush_md(&mut md_buf, &mut segments);
            let mut alert_lines = Vec::new();
            i += 1;
            while i < body_lines.len() {
                if let Some(inner) = strip_one_quote_prefix(body_lines[i]) {
                    alert_lines.push(rewrite_inline_refs(inner, &fn_lookup, cfg.cite_count));
                    i += 1;
                } else {
                    break;
                }
            }
            segments.push(DocSegment::Alert {
                kind_tag,
                kind,
                title,
                body: alert_lines.join("\n"),
            });
            continue;
        }

        // Registered block tags (`<details>`, `<antThinking>`, `<antArtifact>`, ...).
        if let Some((tag, attrs, self_closing, rest)) = parse_opening_tag(line, &active_tags) {
            flush_md(&mut md_buf, &mut segments);
            if self_closing {
                segments.push(DocSegment::Tag {
                    tag,
                    attrs,
                    summary: None,
                    body: String::new(),
                    unclosed: false,
                });
                i += 1;
                continue;
            }

            let mut summary: Option<String> = None;
            let mut tag_lines: Vec<String> = Vec::new();
            let mut depth = 1usize;
            let mut unclosed = true;

            if !rest.is_empty() {
                if let Some((sum_txt, after_sum)) = extract_inline_summary(rest) {
                    summary = Some(sum_txt);
                    if !after_sum.is_empty() {
                        if let Some((pos, _)) = find_closing_tag(after_sum, &tag) {
                            let before = after_sum[..pos].trim();
                            if !before.is_empty() {
                                tag_lines.push(rewrite_inline_refs(
                                    before,
                                    &fn_lookup,
                                    cfg.cite_count,
                                ));
                            }
                            unclosed = false;
                            depth = 0;
                        } else {
                            tag_lines.push(rewrite_inline_refs(
                                after_sum,
                                &fn_lookup,
                                cfg.cite_count,
                            ));
                        }
                    }
                } else if let Some((pos, _)) = find_closing_tag(rest, &tag) {
                    let before = rest[..pos].trim();
                    if !before.is_empty() {
                        tag_lines.push(rewrite_inline_refs(before, &fn_lookup, cfg.cite_count));
                    }
                    unclosed = false;
                    depth = 0;
                } else {
                    tag_lines.push(rewrite_inline_refs(rest, &fn_lookup, cfg.cite_count));
                }
            }

            i += 1;
            let same_tag_set: BTreeSet<String> = std::iter::once(tag.clone()).collect();
            let mut inner_fence: Option<FenceState> = None;
            while depth > 0 && i < body_lines.len() {
                let dline = body_lines[i];
                if let Some(open) = inner_fence {
                    tag_lines.push(dline.to_owned());
                    if is_fence_close(dline, open) {
                        inner_fence = None;
                    }
                    i += 1;
                    continue;
                }
                if let Some(open) = parse_fence_open(dline) {
                    inner_fence = Some(open);
                    tag_lines.push(dline.to_owned());
                    i += 1;
                    continue;
                }
                if summary.is_none()
                    && tag_lines.iter().all(|l| l.trim().is_empty())
                    && let Some((sum_txt, after_sum)) = extract_inline_summary(dline)
                {
                    summary = Some(sum_txt);
                    if !after_sum.is_empty() {
                        tag_lines.push(rewrite_inline_refs(after_sum, &fn_lookup, cfg.cite_count));
                    }
                    i += 1;
                    continue;
                }
                if parse_opening_tag(dline, &same_tag_set)
                    .is_some_and(|(_, _, sc, _)| !sc)
                {
                    depth += 1;
                    tag_lines.push(dline.to_owned());
                    i += 1;
                    continue;
                }
                if is_closing_tag_line(dline, &tag) {
                    depth -= 1;
                    i += 1;
                    if depth == 0 {
                        unclosed = false;
                        break;
                    }
                    tag_lines.push(dline.to_owned());
                    continue;
                }
                tag_lines.push(rewrite_inline_refs(dline, &fn_lookup, cfg.cite_count));
                i += 1;
            }
            segments.push(DocSegment::Tag {
                tag,
                attrs,
                summary,
                body: tag_lines.join("\n").trim().to_owned(),
                unclosed,
            });
            continue;
        }

        // GFM pipe table segment (enables hover floating Copy Table TSV pill).
        if is_table_row_line(line)
            && i + 1 < body_lines.len()
            && is_table_delimiter_row(body_lines[i + 1])
        {
            flush_md(&mut md_buf, &mut segments);
            let mut tbl_lines = Vec::new();
            tbl_lines.push(rewrite_inline_refs(line, &fn_lookup, cfg.cite_count));
            tbl_lines.push(body_lines[i + 1].to_owned());
            i += 2;
            while i < body_lines.len() && is_table_row_line(body_lines[i]) {
                tbl_lines.push(rewrite_inline_refs(body_lines[i], &fn_lookup, cfg.cite_count));
                i += 1;
            }
            let raw_only = tbl_lines.join("\n");
            let tsv = extract_table_tsv(&raw_only);
            let raw = with_ref_defs(&raw_only, &ref_defs_block);
            segments.push(DocSegment::Table { raw, tsv });
            continue;
        }

        md_buf.push(rewrite_inline_refs(line, &fn_lookup, cfg.cite_count));
        i += 1;
    }
    flush_md(&mut md_buf, &mut segments);

    SegmentedDoc {
        segments,
        footnotes,
        ref_defs_block,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_cfg<'a>(custom_tags: &'a BTreeSet<String>) -> SegmentConfig<'a> {
        SegmentConfig {
            cite_count: 0,
            enable_alerts: true,
            allow_custom_alerts: false,
            custom_tags,
            enable_details: true,
            enable_footnotes: true,
        }
    }

    #[test]
    fn code_fences_protect_alerts_details_tables_and_footnotes() {
        let doc = "\
```markdown
> [!NOTE]
> Not an alert
<details>
<summary>Hidden</summary>
</details>
<antThinking>
Not a tag
</antThinking>
| A | B |
| - | - |
| 1 | 2 |
[^fake]: should stay inside code
```";
        let mut tags = BTreeSet::new();
        tags.insert("antthinking".to_owned());
        let seg = segment_document(
            doc,
            SegmentConfig {
                cite_count: 2,
                allow_custom_alerts: true,
                ..default_cfg(&tags)
            },
        );
        assert!(seg.footnotes.is_empty());
        assert_eq!(seg.segments.len(), 1);
        assert!(matches!(seg.segments[0], DocSegment::Markdown(_)));
    }

    #[test]
    fn extracts_footnotes_and_rewrites_inline_refs_safely() {
        let doc = "\
See claim[^alpha] and source [1], skip `[1]` and [link](https://example.com) and ![img](a.png).

[^alpha]: First footnote
  with continuation.
[^beta]: Second footnote.";
        let tags = BTreeSet::new();
        let seg = segment_document(
            doc,
            SegmentConfig {
                cite_count: 2,
                ..default_cfg(&tags)
            },
        );
        assert_eq!(seg.footnotes.len(), 2);
        assert_eq!(seg.footnotes[0].label, "alpha");
        assert_eq!(seg.footnotes[0].text, "First footnote with continuation.");
        let DocSegment::Markdown(md) = &seg.segments[0] else {
            panic!("expected markdown segment");
        };
        assert!(md.contains("[1](#__md_fn_1)"));
        assert!(md.contains("[1](#__md_cite_1)"));
        assert!(md.contains("`[1]`"));
        assert!(md.contains("[link](https://example.com)"));
        assert!(md.contains("![img](a.png)"));
    }

    #[test]
    fn preserves_link_reference_definitions_across_segments() {
        let doc = "\
Read [Docs][ref-docs] before the alert.

> [!NOTE]
> Also see [Docs][ref-docs].

| Col | Link |
| --- | --- |
| 1 | [Docs][ref-docs] |

[ref-docs]: https://ant.design \"Ant Design\"";
        let tags = BTreeSet::new();
        let seg = segment_document(doc, default_cfg(&tags));
        assert!(seg.ref_defs_block.contains("[ref-docs]: https://ant.design"));
        match &seg.segments[0] {
            DocSegment::Markdown(md) => assert!(md.contains("[ref-docs]: https://ant.design")),
            _ => panic!("expected markdown"),
        }
        match &seg.segments[2] {
            DocSegment::Table { raw, tsv } => {
                assert!(raw.contains("[ref-docs]: https://ant.design"));
                assert!(!tsv.contains("https://ant.design"));
            }
            _ => panic!("expected table"),
        }
    }

    #[test]
    fn parses_all_standard_and_custom_alerts() {
        let doc = "\
> [!NOTE] Custom Note
> Body line 1
> Body line 2

> [!TIP]
> Tip text

> [!IMPORTANT]
> Important text

> [!WARNING]
> Warning text

> [!CAUTION]
> Caution text

> [!SUMMARY] TL;DR
> Custom alert body";
        let tags = BTreeSet::new();
        let seg = segment_document(
            doc,
            SegmentConfig {
                allow_custom_alerts: true,
                ..default_cfg(&tags)
            },
        );
        assert_eq!(seg.segments.len(), 6);
        assert_eq!(
            seg.segments[0],
            DocSegment::Alert {
                kind_tag: "NOTE".into(),
                kind: Some(MarkdownAlertKind::Note),
                title: Some("Custom Note".into()),
                body: "Body line 1\nBody line 2".into(),
            }
        );
        assert!(matches!(
            seg.segments[5],
            DocSegment::Alert {
                ref kind_tag,
                kind: None,
                ..
            } if kind_tag == "SUMMARY"
        ));
    }

    #[test]
    fn parses_custom_tags_attrs_nesting_and_unclosed_streaming() {
        let doc = "\
<antArtifact identifier=\"gpu-1\" title=\"Frame Budget\" open>
Outer
<antArtifact identifier=\"gpu-2\" title=\"Inner\">
Nested
</antArtifact>
</antArtifact>

<antThinking duration=\"1.2s\">
Partial thought";
        let mut tags = BTreeSet::new();
        tags.insert("antartifact".to_owned());
        tags.insert("antthinking".to_owned());
        let seg = segment_document(doc, default_cfg(&tags));
        assert_eq!(seg.segments.len(), 2);
        match &seg.segments[0] {
            DocSegment::Tag {
                tag,
                attrs,
                unclosed,
                body,
                ..
            } => {
                assert_eq!(tag, "antartifact");
                assert_eq!(attrs.get("identifier").map(String::as_str), Some("gpu-1"));
                assert_eq!(attrs.get("title").map(String::as_str), Some("Frame Budget"));
                assert_eq!(attrs.get("open").map(String::as_str), Some("true"));
                assert!(!*unclosed);
                assert!(body.contains("Nested"));
            }
            _ => panic!("expected antartifact tag"),
        }
        match &seg.segments[1] {
            DocSegment::Tag {
                tag,
                attrs,
                unclosed,
                body,
                ..
            } => {
                assert_eq!(tag, "antthinking");
                assert_eq!(attrs.get("duration").map(String::as_str), Some("1.2s"));
                assert!(*unclosed);
                assert_eq!(body, "Partial thought");
            }
            _ => panic!("expected antthinking tag"),
        }
    }

    #[test]
    fn extracts_fence_info_titles_matching_rune_kit_ordinals() {
        let doc = "\
```rust title=\"src/pipeline.rs\"
fn main() {}
```

```diff
- a
+ b
```

```mermaid title=\"Data Flow\"
flowchart LR
  A --> B
```

```metric filename=\"fps.metric\"
fps: 60
```";
        let infos = extract_fence_infos(doc);
        assert_eq!(infos.source_infos.len(), 3);
        assert_eq!(infos.source_infos[0].lang, "rust");
        assert_eq!(
            infos.source_infos[0].title.as_deref(),
            Some("src/pipeline.rs")
        );
        assert_eq!(infos.source_infos[1].lang, "mermaid");
        assert_eq!(infos.source_infos[1].title.as_deref(), Some("Data Flow"));
        assert_eq!(infos.source_infos[2].lang, "metric");
        assert_eq!(infos.source_infos[2].title.as_deref(), Some("fps.metric"));
        assert_eq!(infos.diff_infos.len(), 1);
        assert_eq!(infos.diff_infos[0].lang, "diff");
    }

    #[test]
    fn parses_gfm_table_and_extracts_tsv() {
        let doc = "\
Intro

| Name | Latency | Status |
| :--- | ---: | :---: |
| Parser | 1.2ms | OK |
| Render | 3.4ms | OK |

Outro";
        let tags = BTreeSet::new();
        let seg = segment_document(doc, default_cfg(&tags));
        assert_eq!(seg.segments.len(), 3);
        match &seg.segments[1] {
            DocSegment::Table { raw, tsv } => {
                assert!(raw.contains("| :--- |"));
                assert_eq!(
                    tsv,
                    "Name\tLatency\tStatus\nParser\t1.2ms\tOK\nRender\t3.4ms\tOK"
                );
            }
            _ => panic!("expected table"),
        }
    }
}
