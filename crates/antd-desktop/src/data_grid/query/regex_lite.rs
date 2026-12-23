//! Compact, zero-dependency, linear-time safe Thompson-NFA regex & whole-word matcher for `find`.
//! Supports `.`, `*`, `+`, `?`, lazy `*?`/`+?`/`??`, `^`, `$`, `[a-z]`/`[^0-9]`,
//! `\d`/`\w`/`\s`, `()`, and `|`.

const MAX_REGEX_DEPTH: usize = 64;

#[derive(Clone, Debug)]
enum ClassItem {
    Single(char),
    Range(char, char),
    Digit,
    Word,
    Space,
}

#[derive(Clone, Debug)]
enum Atom {
    Any,
    Lit(char),
    Class { negated: bool, items: Vec<ClassItem> },
    Digit,
    Word,
    Space,
    Start,
    End,
    Group(Vec<Vec<Piece>>),
}

impl Atom {
    fn matches(&self, ch: char, ci: bool) -> bool {
        let eq = |a: char, b: char| {
            if ci { a.eq_ignore_ascii_case(&b) || a.to_lowercase().eq(b.to_lowercase()) } else { a == b }
        };
        match self {
            Self::Any => ch != '\n',
            Self::Lit(c) => eq(ch, *c),
            Self::Digit => ch.is_ascii_digit(),
            Self::Word => ch.is_alphanumeric() || ch == '_',
            Self::Space => ch.is_whitespace(),
            Self::Class { negated, items } => {
                let hit = items.iter().any(|it| match it {
                    ClassItem::Single(c) => eq(ch, *c),
                    ClassItem::Range(a, b) => {
                        if ci {
                            let lc = ch.to_ascii_lowercase();
                            lc >= a.to_ascii_lowercase() && lc <= b.to_ascii_lowercase()
                        } else {
                            ch >= *a && ch <= *b
                        }
                    }
                    ClassItem::Digit => ch.is_ascii_digit(),
                    ClassItem::Word => ch.is_alphanumeric() || ch == '_',
                    ClassItem::Space => ch.is_whitespace(),
                });
                if *negated { !hit } else { hit }
            }
            Self::Start | Self::End | Self::Group(_) => false,
        }
    }
}

#[derive(Clone, Debug)]
struct Piece {
    atom: Atom,
    min: usize,
    max: Option<usize>,
    lazy: bool,
}

#[derive(Clone, Debug)]
enum Inst {
    Match,
    Jump(usize),
    Split(usize, usize),
    AssertStart,
    AssertEnd,
    Consume(Atom),
}

/// Compiled linear-time NFA regex.
#[derive(Clone, Debug)]
pub struct SafeRegex {
    insts: Vec<Inst>,
    case_sensitive: bool,
    lazy_any: bool,
}

/// Reusable NFA simulation buffers to avoid per-cell allocation during Find scans.
pub(crate) struct RegexScratch {
    chars: Vec<(usize, char)>,
    cur: Vec<usize>,
    next: Vec<usize>,
    stack: Vec<usize>,
}

impl RegexScratch {
    pub(crate) fn new(state_count: usize) -> Self {
        Self { chars: Vec::new(), cur: vec![0; state_count], next: vec![0; state_count], stack: Vec::with_capacity(state_count.min(64)) }
    }
}

struct Parser<'a> { chars: &'a [char], pos: usize, depth: usize, lazy_any: bool }

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> { self.chars.get(self.pos).copied() }
    fn next(&mut self) -> Option<char> { let c = self.peek()?; self.pos += 1; Some(c) }
    fn parse_alt(&mut self) -> Result<Vec<Vec<Piece>>, String> {
        let mut out = vec![self.parse_seq()?];
        while self.peek() == Some('|') { self.pos += 1; out.push(self.parse_seq()?); }
        Ok(out)
    }
    fn parse_seq(&mut self) -> Result<Vec<Piece>, String> {
        let mut out = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' { break; }
            let atom = self.parse_atom()?;
            let (min, max) = match self.peek() {
                Some('*') => { self.pos += 1; (0, None) }
                Some('+') => { self.pos += 1; (1, None) }
                Some('?') => { self.pos += 1; (0, Some(1)) }
                _ => (1, Some(1)),
            };
            let lazy = if (min, max) != (1, Some(1)) && self.peek() == Some('?') {
                self.pos += 1;
                self.lazy_any = true;
                true
            } else { false };
            out.push(Piece { atom, min, max, lazy });
        }
        Ok(out)
    }
    fn parse_atom(&mut self) -> Result<Atom, String> {
        match self.next().ok_or("unexpected end of regex")? {
            '.' => Ok(Atom::Any),
            '^' => Ok(Atom::Start),
            '$' => Ok(Atom::End),
            '(' => {
                if self.depth >= MAX_REGEX_DEPTH { return Err("regex nesting depth limit exceeded".into()); }
                self.depth += 1;
                let b = self.parse_alt()?;
                self.depth -= 1;
                if self.next() != Some(')') { return Err("unclosed '(' in regex".into()); }
                Ok(Atom::Group(b))
            }
            '[' => self.parse_class(),
            '\\' => Ok(match self.next().ok_or("trailing '\\' in regex")? {
                'd' => Atom::Digit,
                'w' => Atom::Word,
                's' => Atom::Space,
                o => Atom::Lit(o),
            }),
            o => Ok(Atom::Lit(o)),
        }
    }
    fn parse_class(&mut self) -> Result<Atom, String> {
        let negated = if self.peek() == Some('^') { self.pos += 1; true } else { false };
        let mut items = Vec::new();
        while let Some(c) = self.next() {
            if c == ']' { return Ok(Atom::Class { negated, items }); }
            if c == '\\' {
                items.push(match self.next().ok_or("trailing '\\' in char class")? {
                    'd' => ClassItem::Digit,
                    'w' => ClassItem::Word,
                    's' => ClassItem::Space,
                    o => ClassItem::Single(o),
                });
            } else if self.peek() == Some('-') && self.chars.get(self.pos + 1).is_some_and(|&n| n != ']') {
                self.pos += 1;
                items.push(ClassItem::Range(c, self.next().ok_or("unterminated range in char class")?));
            } else {
                items.push(ClassItem::Single(c));
            }
        }
        Err("unclosed '[' in regex".into())
    }
}

fn compile_branches(branches: &[Vec<Piece>], out: &mut Vec<Inst>) {
    let mut jumps = Vec::new();
    for (i, b) in branches.iter().enumerate() {
        if i + 1 < branches.len() {
            let split = out.len();
            out.push(Inst::Split(split + 1, 0));
            compile_seq(b, out);
            jumps.push(out.len());
            out.push(Inst::Jump(0));
            let next_b = out.len();
            out[split] = Inst::Split(split + 1, next_b);
        } else {
            compile_seq(b, out);
        }
    }
    let end = out.len();
    for j in jumps { out[j] = Inst::Jump(end); }
}

fn compile_atom(atom: &Atom, out: &mut Vec<Inst>) {
    match atom {
        Atom::Start => out.push(Inst::AssertStart),
        Atom::End => out.push(Inst::AssertEnd),
        Atom::Group(b) => compile_branches(b, out),
        other => out.push(Inst::Consume(other.clone())),
    }
}

fn compile_seq(seq: &[Piece], out: &mut Vec<Inst>) {
    for p in seq {
        match (p.min, p.max) {
            (1, Some(1)) => compile_atom(&p.atom, out),
            (0, Some(1)) => {
                let s = out.len();
                out.push(Inst::Split(0, 0));
                compile_atom(&p.atom, out);
                let after = out.len();
                out[s] = if p.lazy { Inst::Split(after, s + 1) } else { Inst::Split(s + 1, after) };
            }
            (0, None) => {
                let s = out.len();
                out.push(Inst::Split(0, 0));
                compile_atom(&p.atom, out);
                out.push(Inst::Jump(s));
                let after = out.len();
                out[s] = if p.lazy { Inst::Split(after, s + 1) } else { Inst::Split(s + 1, after) };
            }
            (1, None) => {
                let body = out.len();
                compile_atom(&p.atom, out);
                let after = out.len() + 1;
                out.push(if p.lazy { Inst::Split(after, body) } else { Inst::Split(body, after) });
            }
            _ => compile_atom(&p.atom, out),
        }
    }
}

impl SafeRegex {
    pub fn compile(pattern: &str, case_sensitive: bool) -> Result<Self, String> {
        let chars: Vec<char> = pattern.chars().collect();
        let mut p = Parser { chars: &chars, pos: 0, depth: 0, lazy_any: false };
        let branches = p.parse_alt()?;
        if p.pos != chars.len() { return Err("unexpected ')' in regex".into()); }
        let mut insts = Vec::new();
        compile_branches(&branches, &mut insts);
        insts.push(Inst::Match);
        Ok(Self { insts, case_sensitive, lazy_any: p.lazy_any })
    }

    pub fn find_all(&self, haystack: &str) -> Vec<(usize, usize)> {
        let mut scratch = RegexScratch::new(self.insts.len());
        self.find_all_with_scratch(haystack, &mut scratch)
    }

    fn scan(&self, haystack: &str, scratch: &mut RegexScratch, mut emit: impl FnMut(usize, usize)) {
        scratch.chars.clear();
        scratch.chars.extend(haystack.char_indices());
        let total = haystack.len();
        let mut i = 0usize;
        while i <= scratch.chars.len() {
            if let Some(end_ci) = self.match_from(scratch, i) {
                let sb = scratch.chars.get(i).map_or(total, |&(b, _)| b);
                let eb = scratch.chars.get(end_ci).map_or(total, |&(b, _)| b);
                emit(sb, eb);
                if scratch.chars.is_empty() { break; }
                i = if end_ci == i { i + 1 } else { end_ci };
            } else {
                i += 1;
            }
        }
    }

    pub(crate) fn find_all_with_scratch(&self, haystack: &str, scratch: &mut RegexScratch) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        self.scan(haystack, scratch, |s, e| out.push((s, e)));
        out
    }

    pub(crate) fn count_with_scratch(&self, haystack: &str, whole_word: bool, scratch: &mut RegexScratch) -> usize {
        let mut count = 0usize;
        self.scan(haystack, scratch, |s, e| {
            if !whole_word || is_whole_word_boundary(haystack, s, e) { count += 1; }
        });
        count
    }

    fn match_from(&self, sc: &mut RegexScratch, start: usize) -> Option<usize> {
        let n = self.insts.len();
        if sc.cur.len() != n { sc.cur.resize(n, 0); sc.next.resize(n, 0); }
        sc.cur.fill(0);
        let clen = sc.chars.len();
        let add = |states: &mut [usize], stack: &mut Vec<usize>, pc: usize, pos: usize| {
            stack.clear();
            stack.push(pc);
            while let Some(ip) = stack.pop() {
                if states[ip] != 0 { continue; }
                states[ip] = 1;
                match &self.insts[ip] {
                    Inst::Jump(t) => stack.push(*t),
                    Inst::Split(a, b) => { stack.push(*b); stack.push(*a); }
                    Inst::AssertStart if pos == 0 => stack.push(ip + 1),
                    Inst::AssertEnd if pos == clen => stack.push(ip + 1),
                    _ => {}
                }
            }
        };
        add(&mut sc.cur, &mut sc.stack, 0, start);
        let mut best = None;
        let mut pos = start;
        loop {
            if sc.cur[n - 1] != 0 {
                best = Some(pos);
                if self.lazy_any { return best; }
            }
            if pos >= clen { break; }
            sc.next.fill(0);
            let ch = sc.chars[pos].1;
            let mut any = false;
            for pc in 0..n {
                if sc.cur[pc] == 0 { continue; }
                if let Inst::Consume(atom) = &self.insts[pc] && atom.matches(ch, !self.case_sensitive) {
                    add(&mut sc.next, &mut sc.stack, pc + 1, pos + 1);
                    any = true;
                }
            }
            if !any { break; }
            std::mem::swap(&mut sc.cur, &mut sc.next);
            pos += 1;
        }
        best
    }
}

/// Checks whether a byte range `[start, end)` sits on word boundaries (`\b`).
pub fn is_whole_word_boundary(haystack: &str, start: usize, end: usize) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    haystack[..start].chars().next_back().is_none_or(|c| !is_word(c))
        && haystack[end..].chars().next().is_none_or(|c| !is_word(c))
}
