//! Pure-Rust LCS diff engine supporting ignore-whitespace comparison, token-level inline
//! changed-range extraction, hunk segmentation, and per-hunk `+N / -M` statistics.

use std::ops::Range;

/// Kind of line inside a computed diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

/// Single rendered line inside a diff hunk or collapsed context region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub text: String,
}

/// Contiguous block of changed lines flanked by `context` unchanged lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffHunk {
    pub id: usize,
    pub lines: Vec<DiffLine>,
    pub old_start: usize,
    pub new_start: usize,
    pub added: usize,
    pub removed: usize,
}

#[derive(Clone, Debug)]
pub(crate) enum DiffSegment {
    Collapsed { id: usize, lines: Vec<DiffLine> },
    Hunk(DiffHunk),
}

/// Computes pure-Rust LCS line diff hunks with default exact whitespace comparison.
pub fn compute_diff_hunks(old_text: &str, new_text: &str, context: usize) -> Vec<DiffHunk> {
    compute_diff_hunks_with_options(old_text, new_text, context, false)
}

/// Computes pure-Rust LCS line diff hunks with optional whitespace normalization.
pub fn compute_diff_hunks_with_options(
    old_text: &str,
    new_text: &str,
    context: usize,
    ignore_whitespace: bool,
) -> Vec<DiffHunk> {
    let all = compute_all_diff_lines(old_text, new_text, ignore_whitespace);
    segment_diff_lines(&all, context)
        .into_iter()
        .filter_map(|seg| match seg {
            DiffSegment::Hunk(h) => Some(h),
            DiffSegment::Collapsed { .. } => None,
        })
        .collect()
}

/// Computes the single bounding byte range of changed substring between paired lines.
pub fn compute_inline_diff_spans(
    old_line: &str,
    new_line: &str,
) -> (Option<Range<usize>>, Option<Range<usize>>) {
    if old_line == new_line {
        return (None, None);
    }
    let ob = old_line.as_bytes();
    let nb = new_line.as_bytes();
    let mut pre = 0usize;
    let max_pre = ob.len().min(nb.len());
    while pre < max_pre && ob[pre] == nb[pre] {
        pre += 1;
    }
    while pre > 0 && (!old_line.is_char_boundary(pre) || !new_line.is_char_boundary(pre)) {
        pre -= 1;
    }
    let mut suf = 0usize;
    let max_suf = (ob.len() - pre).min(nb.len() - pre);
    while suf < max_suf && ob[ob.len() - 1 - suf] == nb[nb.len() - 1 - suf] {
        suf += 1;
    }
    let mut o_end = ob.len() - suf;
    let mut n_end = nb.len() - suf;
    while o_end < ob.len() && !old_line.is_char_boundary(o_end) {
        o_end += 1;
    }
    while n_end < nb.len() && !new_line.is_char_boundary(n_end) {
        n_end += 1;
    }
    let old_r = (pre < o_end).then_some(pre..o_end);
    let new_r = (pre < n_end).then_some(pre..n_end);
    (old_r, new_r)
}

fn tokenize_with_ranges(line: &str) -> Vec<(Range<usize>, &str)> {
    let mut out = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        let mut end = start + ch.len_utf8();
        let class = if ch.is_alphanumeric() || ch == '_' {
            1
        } else if ch.is_whitespace() {
            2
        } else {
            0
        };
        if class != 0 {
            while let Some(&(next_i, next_ch)) = chars.peek() {
                let nc = if next_ch.is_alphanumeric() || next_ch == '_' {
                    1
                } else if next_ch.is_whitespace() {
                    2
                } else {
                    0
                };
                if nc == class {
                    end = next_i + next_ch.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
        }
        out.push((start..end, &line[start..end]));
    }
    out
}

fn coalesce_ranges(ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        if r.start >= r.end {
            continue;
        }
        if let Some(last) = out.last_mut()
            && r.start <= last.end
        {
            last.end = last.end.max(r.end);
            continue;
        }
        out.push(r);
    }
    out
}

/// Computes token-level inline diff byte ranges so multiple separate edits on one line are each
/// individually highlighted.
pub fn compute_inline_diff_multi_spans(
    old_line: &str,
    new_line: &str,
) -> (Vec<Range<usize>>, Vec<Range<usize>>) {
    if old_line == new_line {
        return (Vec::new(), Vec::new());
    }
    let ot = tokenize_with_ranges(old_line);
    let nt = tokenize_with_ranges(new_line);
    let n = ot.len();
    let m = nt.len();
    if n * m > 12_000 {
        let (ol, nl) = compute_inline_diff_spans(old_line, new_line);
        return (ol.into_iter().collect(), nl.into_iter().collect());
    }
    let cols = m + 1;
    let mut dp = vec![0u16; (n + 1) * cols];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * cols + j] = if ot[i].1 == nt[j].1 {
                dp[(i + 1) * cols + (j + 1)] + 1
            } else {
                dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
            };
        }
    }
    let mut old_r = Vec::new();
    let mut new_r = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if ot[i].1 == nt[j].1 {
            i += 1;
            j += 1;
        } else if dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)] {
            old_r.push(ot[i].0.clone());
            i += 1;
        } else {
            new_r.push(nt[j].0.clone());
            j += 1;
        }
    }
    while i < n {
        old_r.push(ot[i].0.clone());
        i += 1;
    }
    while j < m {
        new_r.push(nt[j].0.clone());
        j += 1;
    }
    (coalesce_ranges(old_r), coalesce_ranges(new_r))
}

fn normalize_ws_key(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(crate) fn compute_all_diff_lines(
    old_text: &str,
    new_text: &str,
    ignore_whitespace: bool,
) -> Vec<DiffLine> {
    let a: Vec<&str> = old_text.lines().collect();
    let b: Vec<&str> = new_text.lines().collect();
    let a_keys: Vec<String> = if ignore_whitespace {
        a.iter().map(|s| normalize_ws_key(s)).collect()
    } else {
        Vec::new()
    };
    let b_keys: Vec<String> = if ignore_whitespace {
        b.iter().map(|s| normalize_ws_key(s)).collect()
    } else {
        Vec::new()
    };
    let eq_at = |i: usize, j: usize| -> bool {
        if ignore_whitespace {
            a_keys[i] == b_keys[j]
        } else {
            a[i] == b[j]
        }
    };

    let n = a.len();
    let m = b.len();

    let mut pre = 0usize;
    while pre < n && pre < m && eq_at(pre, pre) {
        pre += 1;
    }
    let mut suf = 0usize;
    while suf < (n - pre) && suf < (m - pre) && eq_at(n - 1 - suf, m - 1 - suf) {
        suf += 1;
    }

    let mut out = Vec::with_capacity(n.max(m) + 8);
    for (i, line) in a.iter().take(pre).enumerate() {
        out.push(DiffLine {
            kind: DiffLineKind::Context,
            old_line: Some(i + 1),
            new_line: Some(i + 1),
            text: (*line).to_owned(),
        });
    }

    let am = n - suf - pre;
    let bm = m - suf - pre;

    if am * bm <= 160_000 {
        let cols = bm + 1;
        let mut dp = vec![0u32; (am + 1) * cols];
        for i in (0..am).rev() {
            for j in (0..bm).rev() {
                dp[i * cols + j] = if eq_at(pre + i, pre + j) {
                    dp[(i + 1) * cols + (j + 1)] + 1
                } else {
                    dp[(i + 1) * cols + j].max(dp[i * cols + (j + 1)])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < am && j < bm {
            if eq_at(pre + i, pre + j) {
                out.push(DiffLine {
                    kind: DiffLineKind::Context,
                    old_line: Some(pre + i + 1),
                    new_line: Some(pre + j + 1),
                    text: b[pre + j].to_owned(),
                });
                i += 1;
                j += 1;
            } else if dp[(i + 1) * cols + j] >= dp[i * cols + (j + 1)] {
                out.push(DiffLine {
                    kind: DiffLineKind::Removed,
                    old_line: Some(pre + i + 1),
                    new_line: None,
                    text: a[pre + i].to_owned(),
                });
                i += 1;
            } else {
                out.push(DiffLine {
                    kind: DiffLineKind::Added,
                    old_line: None,
                    new_line: Some(pre + j + 1),
                    text: b[pre + j].to_owned(),
                });
                j += 1;
            }
        }
        while i < am {
            out.push(DiffLine {
                kind: DiffLineKind::Removed,
                old_line: Some(pre + i + 1),
                new_line: None,
                text: a[pre + i].to_owned(),
            });
            i += 1;
        }
        while j < bm {
            out.push(DiffLine {
                kind: DiffLineKind::Added,
                old_line: None,
                new_line: Some(pre + j + 1),
                text: b[pre + j].to_owned(),
            });
            j += 1;
        }
    } else {
        for (i, line) in a[pre..(n - suf)].iter().enumerate() {
            out.push(DiffLine {
                kind: DiffLineKind::Removed,
                old_line: Some(pre + i + 1),
                new_line: None,
                text: (*line).to_owned(),
            });
        }
        for (j, line) in b[pre..(m - suf)].iter().enumerate() {
            out.push(DiffLine {
                kind: DiffLineKind::Added,
                old_line: None,
                new_line: Some(pre + j + 1),
                text: (*line).to_owned(),
            });
        }
    }

    for k in 0..suf {
        let oi = n - suf + k;
        let ni = m - suf + k;
        out.push(DiffLine {
            kind: DiffLineKind::Context,
            old_line: Some(oi + 1),
            new_line: Some(ni + 1),
            text: a[oi].to_owned(),
        });
    }
    out
}

pub(crate) fn segment_diff_lines(lines: &[DiffLine], context: usize) -> Vec<DiffSegment> {
    let changed: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.kind != DiffLineKind::Context)
        .map(|(i, _)| i)
        .collect();
    if changed.is_empty() {
        return if lines.is_empty() {
            Vec::new()
        } else {
            vec![DiffSegment::Collapsed {
                id: 0,
                lines: lines.to_vec(),
            }]
        };
    }

    let mut include = vec![false; lines.len()];
    for idx in changed {
        let lo = idx.saturating_sub(context);
        let hi = (idx + context + 1).min(lines.len());
        for flag in &mut include[lo..hi] {
            *flag = true;
        }
    }

    let mut segs = Vec::new();
    let mut i = 0usize;
    let mut hunk_id = 0usize;
    let mut col_id = 0usize;
    while i < lines.len() {
        let flag = include[i];
        let start = i;
        while i < lines.len() && include[i] == flag {
            i += 1;
        }
        if flag {
            let chunk = lines[start..i].to_vec();
            let old_start = chunk.iter().find_map(|l| l.old_line).unwrap_or(1);
            let new_start = chunk.iter().find_map(|l| l.new_line).unwrap_or(1);
            let added = chunk.iter().filter(|l| l.kind == DiffLineKind::Added).count();
            let removed = chunk.iter().filter(|l| l.kind == DiffLineKind::Removed).count();
            segs.push(DiffSegment::Hunk(DiffHunk {
                id: hunk_id,
                lines: chunk,
                old_start,
                new_start,
                added,
                removed,
            }));
            hunk_id += 1;
        } else {
            segs.push(DiffSegment::Collapsed {
                id: col_id,
                lines: lines[start..i].to_vec(),
            });
            col_id += 1;
        }
    }
    segs
}

pub(crate) fn build_split_pairs(lines: &[DiffLine]) -> Vec<(Option<&DiffLine>, Option<&DiffLine>)> {
    let mut out = Vec::with_capacity(lines.len());
    let mut i = 0usize;
    while i < lines.len() {
        match lines[i].kind {
            DiffLineKind::Context => {
                out.push((Some(&lines[i]), Some(&lines[i])));
                i += 1;
            }
            DiffLineKind::Removed => {
                let rem_start = i;
                while i < lines.len() && lines[i].kind == DiffLineKind::Removed {
                    i += 1;
                }
                let add_start = i;
                while i < lines.len() && lines[i].kind == DiffLineKind::Added {
                    i += 1;
                }
                let rem = &lines[rem_start..add_start];
                let add = &lines[add_start..i];
                let pairs = rem.len().max(add.len());
                for k in 0..pairs {
                    out.push((rem.get(k), add.get(k)));
                }
            }
            DiffLineKind::Added => {
                out.push((None, Some(&lines[i])));
                i += 1;
            }
        }
    }
    out
}

pub(crate) fn compute_unified_inline_highlights(lines: &[DiffLine]) -> Vec<Vec<Range<usize>>> {
    let mut out = vec![Vec::new(); lines.len()];
    let mut i = 0usize;
    while i < lines.len() {
        if lines[i].kind == DiffLineKind::Removed {
            let rem_start = i;
            while i < lines.len() && lines[i].kind == DiffLineKind::Removed {
                i += 1;
            }
            let add_start = i;
            while i < lines.len() && lines[i].kind == DiffLineKind::Added {
                i += 1;
            }
            let paired = (add_start - rem_start).min(i - add_start);
            for k in 0..paired {
                let (ol, nl) = compute_inline_diff_multi_spans(
                    &lines[rem_start + k].text,
                    &lines[add_start + k].text,
                );
                out[rem_start + k] = ol;
                out[add_start + k] = nl;
            }
        } else {
            i += 1;
        }
    }
    out
}

pub(crate) fn split_row_count(lines: &[DiffLine]) -> usize {
    build_split_pairs(lines).len()
}
