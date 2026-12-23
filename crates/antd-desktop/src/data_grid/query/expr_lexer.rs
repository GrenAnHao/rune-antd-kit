//! Shared tokenizer for advanced filter expressions and formula expressions.

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum ExprToken {
    Column(String),
    Ident(String),
    Str(String),
    Num(f64),
    Op(String),
    LParen,
    RParen,
    Comma,
}

pub(crate) fn tokenize(src: &str, allow_ident_dash: bool) -> Result<Vec<ExprToken>, String> {
    let (mut pos, mut tokens) = (0usize, Vec::new());
    let bytes = src.as_bytes();
    while pos < src.len() {
        let ch = src[pos..].chars().next().unwrap_or(' ');
        if ch.is_whitespace() {
            pos += ch.len_utf8();
            continue;
        }
        let rest = &src[pos..];
        let tok = match ch {
            '[' => {
                pos += 1;
                let start = pos;
                while pos < src.len() && bytes[pos] != b']' {
                    pos += 1;
                }
                if pos >= src.len() {
                    return Err("unterminated [column] reference".into());
                }
                let name = src[start..pos].trim().to_owned();
                pos += 1;
                if name.is_empty() {
                    return Err("empty column reference".into());
                }
                ExprToken::Column(name)
            }
            '"' | '\'' => {
                let quote = ch;
                pos += ch.len_utf8();
                let mut out = String::new();
                loop {
                    if pos >= src.len() {
                        return Err("unterminated string literal".into());
                    }
                    let c = src[pos..].chars().next().unwrap_or('"');
                    pos += c.len_utf8();
                    if c == quote {
                        if src[pos..].starts_with(quote) {
                            out.push(quote);
                            pos += quote.len_utf8();
                            continue;
                        }
                        break;
                    }
                    if c == '\\' && pos < src.len() {
                        let next = src[pos..].chars().next().unwrap_or('\\');
                        out.push(next);
                        pos += next.len_utf8();
                        continue;
                    }
                    out.push(c);
                }
                ExprToken::Str(out)
            }
            '(' => { pos += 1; ExprToken::LParen }
            ')' => { pos += 1; ExprToken::RParen }
            ',' => { pos += 1; ExprToken::Comma }
            '0'..='9' | '.' if ch != '.' || rest[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                let (num, end) = lex_number(src, pos)?;
                pos = end;
                num
            }
            '+' | '-' | '*' | '/' | '%' | '^' | '&' | '|' | '=' | '<' | '>' | '!' => {
                let two = rest.get(..2).unwrap_or("");
                let op = match two {
                    "<=" | ">=" | "<>" | "!=" | "==" | "&&" | "||" => two,
                    _ if ch == '!' => return Err("expected != after !".into()),
                    _ if ch == '|' => return Err("expected || after |".into()),
                    _ => rest.get(..1).unwrap_or(""),
                };
                pos += op.len();
                ExprToken::Op(op.to_owned())
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = pos;
                pos += c.len_utf8();
                while let Some(n) = src[pos..].chars().next() {
                    if n.is_alphanumeric() || matches!(n, '_' | '.') || (allow_ident_dash && n == '-') {
                        pos += n.len_utf8();
                    } else {
                        break;
                    }
                }
                ExprToken::Ident(src[start..pos].to_owned())
            }
            other => return Err(format!("unexpected character '{other}'")),
        };
        tokens.push(tok);
    }
    Ok(tokens)
}

fn lex_number(src: &str, start: usize) -> Result<(ExprToken, usize), String> {
    let (mut pos, mut seen_dot) = (start, false);
    while let Some(c) = src[pos..].chars().next() {
        if c.is_ascii_digit() {
            pos += 1;
        } else if c == '.' && !seen_dot {
            seen_dot = true;
            pos += 1;
        } else if c == 'e' || c == 'E' {
            pos += 1;
            if let Some(sign) = src[pos..].chars().next()
                && (sign == '+' || sign == '-')
            {
                pos += 1;
            }
            while let Some(d) = src[pos..].chars().next() {
                if d.is_ascii_digit() {
                    pos += 1;
                } else {
                    break;
                }
            }
            break;
        } else {
            break;
        }
    }
    let raw = &src[start..pos];
    raw.parse::<f64>()
        .map(|v| (ExprToken::Num(v), pos))
        .map_err(|_| format!("invalid number '{raw}'"))
}
