//! Shared WCAG AA syntax highlighter for `DiffViewer`, `LogViewer` JSON drawers, `JsonTree`
//! raw view, and workspace source tabs. Uses `rune_kit_core::syntax::Highlighter` first and
//! falls back to a deterministic pure-Rust tokenizer for Rust, TS/JS, JSON, YAML, and TOML.

use antd_tokens::types::hex;
use rune::{Color, Span};
use rune_kit_core::syntax::{Highlighter, Paint, Syntax};

use super::ensure_dev_aa;

fn norm_language(lang: &str) -> &'static str {
    match lang.trim().to_ascii_lowercase().as_str() {
        "rs" | "rust" => "rust",
        "ts" | "tsx" | "typescript" => "ts",
        "js" | "jsx" | "mjs" | "javascript" => "js",
        "json" | "jsonc" => "json",
        "yaml" | "yml" => "yaml",
        "toml" | "env" => "toml",
        "wgsl" | "glsl" => "rust",
        "css" | "scss" => "css",
        "md" | "markdown" => "markdown",
        _ => "text",
    }
}

fn syntax_kind_color(kind: Syntax, dark: bool) -> Color {
    match (kind, dark) {
        (Syntax::Keyword, true) => hex(0xFF7B72),
        (Syntax::Keyword, false) => hex(0xCF222E),
        (Syntax::String, true) => hex(0xA5D6FF),
        (Syntax::String, false) => hex(0x0A6A34),
        (Syntax::Comment, true) => hex(0x8B949E),
        (Syntax::Comment, false) => hex(0x57606A),
        (Syntax::Number, true) => hex(0xF2CC60),
        (Syntax::Number, false) => hex(0x953800),
        (Syntax::Type, true) => hex(0xFFA657),
        (Syntax::Type, false) => hex(0x8250DF),
        (Syntax::Function, true) => hex(0xD2A8FF),
        (Syntax::Function, false) => hex(0x6639BA),
        (Syntax::Property | Syntax::Attribute, true) => hex(0x79C0FF),
        (Syntax::Property | Syntax::Attribute, false) => hex(0x0550AE),
        (Syntax::Operator | Syntax::Regex, true) => hex(0x56D4DD),
        (Syntax::Operator | Syntax::Regex, false) => hex(0x0E7490),
        (Syntax::Variable | Syntax::Parameter, true) => hex(0xE6EDF3),
        (Syntax::Variable | Syntax::Parameter, false) => hex(0x1F2328),
        (Syntax::Punctuation, true) => hex(0x9EA7B3),
        (Syntax::Punctuation, false) => hex(0x57606A),
        (Syntax::Inserted, true) => hex(0x56D364),
        (Syntax::Inserted, false) => hex(0x1A7F37),
        (Syntax::Deleted, true) => hex(0xFF7B72),
        (Syntax::Deleted, false) => hex(0xCF222E),
        (Syntax::Heading | Syntax::Link, true) => hex(0x79C0FF),
        (Syntax::Heading | Syntax::Link, false) => hex(0x0550AE),
        (_, true) => hex(0xE6EDF3),
        (_, false) => hex(0x1F2328),
    }
}

/// Highlights one source line into WCAG AA (`>= 4.5:1`) [`Span`]s against `row_bg`.
pub fn highlight_code_line(lang: &str, line: &str, row_bg: Color, dark: bool) -> Vec<Span> {
    if line.is_empty() {
        return Vec::new();
    }
    let norm = norm_language(lang);
    if norm == "text" {
        return Vec::new();
    }

    let hl = Highlighter::builtin().highlight(Some(norm), line);
    let mut spans = Vec::with_capacity(hl.len());
    for (r, paint) in hl.iter() {
        let s = r.start.min(line.len());
        let e = r.end.min(line.len());
        if s < e && line.is_char_boundary(s) && line.is_char_boundary(e) {
            let raw = match *paint {
                Paint::Kind(k) => syntax_kind_color(k, dark),
                Paint::Color(c) => c,
            };
            let aa = ensure_dev_aa(raw, row_bg, dark);
            spans.push(Span::new(s, e).color(aa));
        }
    }
    if !spans.is_empty() {
        return spans;
    }

    fallback_tokenize_line(norm, line, row_bg, dark)
}

/// Deterministic fallback tokenizer ensuring Rust, TS/JS, JSON, YAML, and TOML always get crisp
/// keyword/string/comment/number/type coloring even when the embedded lexer emits no ranges.
fn fallback_tokenize_line(norm: &str, line: &str, row_bg: Color, dark: bool) -> Vec<Span> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    let push_aa = |out: &mut Vec<Span>, s: usize, e: usize, kind: Syntax| {
        if s < e && line.is_char_boundary(s) && line.is_char_boundary(e) {
            let col = ensure_dev_aa(syntax_kind_color(kind, dark), row_bg, dark);
            out.push(Span::new(s, e).color(col));
        }
    };

    while i < len {
        let b = bytes[i];
        // Line comments
        if (matches!(norm, "rust" | "ts" | "js" | "css") && b == b'/' && bytes.get(i + 1) == Some(&b'/'))
            || (matches!(norm, "yaml" | "toml") && b == b'#')
        {
            push_aa(&mut out, i, len, Syntax::Comment);
            break;
        }
        // Quoted string literal
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(len);
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            // Distinguish JSON object keys ("key":) from string values
            let mut look = i;
            while look < len && bytes[look].is_ascii_whitespace() {
                look += 1;
            }
            let kind = if norm == "json" && bytes.get(look) == Some(&b':') {
                Syntax::Property
            } else {
                Syntax::String
            };
            push_aa(&mut out, start, i, kind);
            continue;
        }
        // Numeric literal
        if b.is_ascii_digit()
            && (i == 0 || (!bytes[i - 1].is_ascii_alphanumeric() && bytes[i - 1] != b'_'))
        {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'.' || bytes[i] == b'_')
            {
                i += 1;
            }
            push_aa(&mut out, start, i, Syntax::Number);
            continue;
        }
        // Identifier / keyword / type
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'-') {
                if bytes[i] == b'-' && !matches!(norm, "yaml" | "toml" | "css") {
                    break;
                }
                i += 1;
            }
            let word = &line[start..i];
            if matches!(norm, "yaml" | "toml") {
                let mut look = i;
                while look < len && bytes[look].is_ascii_whitespace() {
                    look += 1;
                }
                if bytes.get(look) == Some(&b':') || bytes.get(look) == Some(&b'=') {
                    push_aa(&mut out, start, i, Syntax::Property);
                    continue;
                }
            }
            if is_keyword(norm, word) {
                push_aa(&mut out, start, i, Syntax::Keyword);
            } else if is_type_name(norm, word) {
                push_aa(&mut out, start, i, Syntax::Type);
            } else if bytes.get(i) == Some(&b'(') {
                push_aa(&mut out, start, i, Syntax::Function);
            }
            continue;
        }
        i += 1;
    }
    out
}

fn is_keyword(norm: &str, w: &str) -> bool {
    match norm {
        "rust" => matches!(
            w,
            "fn" | "pub" | "struct" | "enum" | "impl" | "trait" | "use" | "mod" | "let" | "mut"
                | "const" | "static" | "if" | "else" | "match" | "for" | "while" | "loop"
                | "return" | "where" | "async" | "await" | "true" | "false" | "self" | "Self"
                | "crate" | "super" | "type" | "as" | "in" | "ref" | "move"
        ),
        "ts" | "js" => matches!(
            w,
            "import" | "export" | "from" | "const" | "let" | "var" | "function" | "return"
                | "if" | "else" | "for" | "while" | "switch" | "case" | "default" | "async"
                | "await" | "class" | "interface" | "type" | "enum" | "extends" | "implements"
                | "new" | "true" | "false" | "null" | "undefined"
        ),
        "json" | "yaml" | "toml" => matches!(w, "true" | "false" | "null" | "True" | "False" | "None"),
        _ => false,
    }
}

fn is_type_name(norm: &str, w: &str) -> bool {
    if matches!(norm, "rust" | "ts" | "js") {
        if matches!(
            w,
            "bool" | "char" | "str" | "f32" | "f64" | "i8" | "i16" | "i32" | "i64" | "isize"
                | "u8" | "u16" | "u32" | "u64" | "usize" | "string" | "number" | "boolean"
                | "void" | "unknown" | "never"
        ) {
            return true;
        }
        return w.bytes().next().is_some_and(|c| c.is_ascii_uppercase())
            && w.bytes().any(|c| c.is_ascii_lowercase());
    }
    false
}
