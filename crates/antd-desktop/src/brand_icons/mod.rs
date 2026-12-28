//! Extended vector icon catalog (brand / AI / auth / messaging icon sets + extended stroke icons).
//!
//! All icons are pure `rune::Icon` statics intended to be rendered through the single unified
//! [`AntIcon`](antd_primitives::icons::AntIcon) component (re-exported under `antd_rune::icons`).
//!
//! - [`brands_a_m`] & [`brands_n_z`]: 382 vendored brand / AI / LLM / auth / messaging icon sets
//!   (`*_MONO`, optional `*_COLOR`, optional `*_INNER`).
//! - [`catalog`]: [`ALL_BRAND_ICONS`] metadata descriptors (`COLOR_PRIMARY`, `Avatar` defaults).
//! - [`stroke_extra`]: 37 extended `24x24` stroke icons, also re-exported at this module's
//!   top level with `STROKE_*` aliases (e.g. `&icons::STROKE_MCP`).
//! - [`model_map`]: Model & provider keyword lookup tables powering
//!   [`find_model_icon`] and [`find_provider_icon`].
//!
//! Generated via `tools/sync_brand_icons.py`.

pub mod brands_a_m;
pub mod brands_n_z;
pub mod catalog;
pub mod stroke_extra;
pub mod model_map;

#[cfg(test)]
mod tests;

pub use antd_primitives::icons::{BrandIconCategory, BrandIconMeta, BrandIconVariant};
pub use brands_a_m::*;
pub use brands_n_z::*;
pub use catalog::ALL_BRAND_ICONS;
pub use stroke_extra::aliases::*;

use rune::Icon;

fn norm_key(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Returns all 382 vendored brand / AI / auth / messaging icon descriptors.
pub const fn brand_icons() -> &'static [BrandIconMeta] {
    ALL_BRAND_ICONS
}

/// Looks up a vendored brand icon descriptor by `id` or `title` (case- and hyphen-insensitive).
pub fn find_brand_icon(name: &str) -> Option<&'static BrandIconMeta> {
    let needle = norm_key(name);
    if needle.is_empty() {
        return None;
    }
    ALL_BRAND_ICONS
        .iter()
        .find(|b| norm_key(b.id) == needle || norm_key(b.title) == needle)
}

/// Matches a simplified `modelConfig.ts` keyword pattern against a lowercased model id.
///
/// Handles plain substrings, `^prefix`, `suffix$`, `(a|b)` alternation, `(.*)` wildcards,
/// `\d` digits, and escaped literals (`\.`).
fn match_model_keyword(model: &str, kw: &str) -> bool {
    let (anchored_start, rest) = match kw.strip_prefix('^') {
        Some(r) => (true, r),
        None => (false, kw),
    };
    let (anchored_end, core) = match rest.strip_suffix('$') {
        Some(r) => (true, r),
        None => (false, rest),
    };

    // Fast path: plain literal substring with no regex metacharacters.
    if !core
        .bytes()
        .any(|b| matches!(b, b'(' | b')' | b'|' | b'\\' | b'*' | b'+' | b'?' | b'^' | b'$'))
    {
        return match (anchored_start, anchored_end) {
            (true, true) => model == core,
            (true, false) => model.starts_with(core),
            (false, true) => model.ends_with(core),
            (false, false) => model.contains(core),
        };
    }

    // General pattern path for the small handful of regex-style keywords in `modelConfig.ts`.
    let m = model.as_bytes();
    let p = core.as_bytes();
    if anchored_start {
        match_at(m, 0, p, 0, anchored_end)
    } else {
        (0..=m.len()).any(|start| match_at(m, start, p, 0, anchored_end))
    }
}

fn match_at(text: &[u8], ti: usize, pat: &[u8], pi: usize, must_end: bool) -> bool {
    if pi == pat.len() {
        return !must_end || ti == text.len();
    }
    match pat[pi] {
        b'^' => ti == 0 && match_at(text, ti, pat, pi + 1, must_end),
        b'$' => ti == text.len() && match_at(text, ti, pat, pi + 1, must_end),
        b'(' => {
            let Some(close) = find_matching_paren(pat, pi) else {
                return false;
            };
            let mut inner = &pat[pi + 1..close];
            if inner.starts_with(b"?:") {
                inner = &inner[2..];
            }
            let after = close + 1;
            let optional = after < pat.len() && pat[after] == b'?';
            let next_pi = if optional { after + 1 } else { after };

            if inner == b".*" {
                return (ti..=text.len()).any(|pos| match_at(text, pos, pat, next_pi, must_end));
            }
            if optional && match_at(text, ti, pat, next_pi, must_end) {
                return true;
            }
            split_top_level_alt(inner).into_iter().any(|alt| {
                let mut combined = Vec::with_capacity(alt.len() + pat.len() - next_pi);
                combined.extend_from_slice(alt);
                combined.extend_from_slice(&pat[next_pi..]);
                match_at(text, ti, &combined, 0, must_end)
            })
        }
        b'\\' if pi + 1 < pat.len() => {
            let esc = pat[pi + 1];
            let quant = pat.get(pi + 2).copied();
            if esc == b'd' && quant == Some(b'+') {
                let mut end = ti;
                while end < text.len() && text[end].is_ascii_digit() {
                    end += 1;
                }
                return (ti + 1..=end).any(|pos| match_at(text, pos, pat, pi + 3, must_end));
            }
            let matched = ti < text.len()
                && if esc == b'd' {
                    text[ti].is_ascii_digit()
                } else {
                    text[ti] == esc
                };
            matched && match_at(text, ti + 1, pat, pi + 2, must_end)
        }
        b'.' => ti < text.len() && match_at(text, ti + 1, pat, pi + 1, must_end),
        ch => ti < text.len() && text[ti] == ch && match_at(text, ti + 1, pat, pi + 1, must_end),
    }
}

fn find_matching_paren(pat: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < pat.len() {
        match pat[i] {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_top_level_alt(inner: &[u8]) -> Vec<&[u8]> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < inner.len() {
        match inner[i] {
            b'\\' => i += 1,
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'|' if depth == 0 => {
                parts.push(&inner[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(&inner[start..]);
    parts
}

/// Resolves an LLM model identifier string to its matching [`BrandIconMeta`] using the
/// built-in keyword precedence table.
pub fn find_model_icon(model: &str) -> Option<&'static BrandIconMeta> {
    let lower = model.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    for (brand_id, keywords) in model_map::MODEL_MAPPINGS {
        if keywords.iter().any(|kw| match_model_keyword(&lower, kw)) {
            return ALL_BRAND_ICONS.iter().find(|b| b.id == *brand_id);
        }
    }
    find_brand_icon(&lower)
}

/// Resolves an inference provider identifier string to its matching [`BrandIconMeta`].
pub fn find_provider_icon(provider: &str) -> Option<&'static BrandIconMeta> {
    let lower = provider.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    for (brand_id, keywords) in model_map::PROVIDER_MAPPINGS {
        if keywords.iter().any(|kw| *kw == lower) {
            return ALL_BRAND_ICONS.iter().find(|b| b.id == *brand_id);
        }
    }
    find_brand_icon(&lower)
}

/// Returns all 37 vendored extended stroke icons `(DisplayName, &Icon)`.
pub const fn stroke_extra_icons() -> &'static [(&'static str, &'static Icon)] {
    stroke_extra::LIST
}

/// Looks up an extended stroke icon by display name or icon id suffix (case-insensitive).
pub fn find_stroke_icon(name: &str) -> Option<&'static Icon> {
    let needle = norm_key(name);
    if needle.is_empty() {
        return None;
    }
    stroke_extra::LIST.iter().find_map(|(display, ic)| {
        let slug = ic.name.trim_start_matches("stroke-extra-");
        (norm_key(display) == needle || norm_key(slug) == needle).then_some(*ic)
    })
}
