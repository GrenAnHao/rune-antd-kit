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
    let mut lexer = Lexer { src, pos: 0, allow_ident_dash };
    let mut tokens = Vec::new();
    while let Some(tok) = lexer.next_token()? {
        tokens.push(tok);
    }
    Ok(tokens)
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    allow_ident_dash: bool,
}

impl<'a> Lexer<'a> {
    fn bytes(&self) -> &[u8] {
        self.src.as_bytes()
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.src[self.pos..].chars().next() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn next_token(&mut self) -> Result<Option<ExprToken>, String> {
        self.skip_ws();
        if self.pos >= self.src.len() {
            return Ok(None);
        }
        let ch = self.src[self.pos..].chars().next().unwrap_or(' ');
        let rest = &self.src[self.pos..];
        match ch {
            '[' => {
                self.pos += 1;
                let start = self.pos;
                while self.pos < self.src.len() && self.bytes()[self.pos] != b']' {
                    self.pos += 1;
                }
                if self.pos >= self.src.len() {
                    return Err("unterminated [column] reference".into());
                }
                let name = self.src[start..self.pos].trim().to_owned();
                self.pos += 1;
                if name.is_empty() {
                    return Err("empty column reference".into());
                }
                Ok(Some(ExprToken::Column(name)))
            }
            '"' | '\'' => {
                let quote = ch;
                self.pos += ch.len_utf8();
                let mut out = String::new();
                loop {
                    if self.pos >= self.src.len() {
                        return Err("unterminated string literal".into());
                    }
                    let c = self.src[self.pos..].chars().next().unwrap_or('"');
                    self.pos += c.len_utf8();
                    if c == quote {
                        if self.src[self.pos..].starts_with(quote) {
                            out.push(quote);
                            self.pos += quote.len_utf8();
                            continue;
                        }
                        break;
                    }
                    if c == '\\' && self.pos < self.src.len() {
                        let next = self.src[self.pos..].chars().next().unwrap_or('\\');
                        out.push(next);
                        self.pos += next.len_utf8();
                        continue;
                    }
                    out.push(c);
                }
                Ok(Some(ExprToken::Str(out)))
            }
            '(' => {
                self.pos += 1;
                Ok(Some(ExprToken::LParen))
            }
            ')' => {
                self.pos += 1;
                Ok(Some(ExprToken::RParen))
            }
            ',' => {
                self.pos += 1;
                Ok(Some(ExprToken::Comma))
            }
            '0'..='9' | '.' if ch != '.' || rest[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                self.lex_number()
            }
            '+' | '-' | '*' | '/' | '%' | '^' | '&' | '=' | '<' | '>' | '!' => {
                let two = rest.get(..2).unwrap_or("");
                let op = match two {
                    "<=" | ">=" | "<>" | "!=" | "==" | "&&" | "||" => two,
                    _ => {
                        if ch == '!' {
                            return Err("expected != after !".into());
                        }
                        rest.get(..1).unwrap_or("")
                    }
                };
                self.pos += op.len();
                Ok(Some(ExprToken::Op(op.to_owned())))
            }
            c if c.is_alphabetic() || c == '_' => {
                let start = self.pos;
                self.pos += c.len_utf8();
                while let Some(n) = self.src[self.pos..].chars().next() {
                    if n.is_alphanumeric()
                        || matches!(n, '_' | '.')
                        || (self.allow_ident_dash && n == '-')
                    {
                        self.pos += n.len_utf8();
                    } else {
                        break;
                    }
                }
                Ok(Some(ExprToken::Ident(self.src[start..self.pos].to_owned())))
            }
            other => Err(format!("unexpected character '{other}'")),
        }
    }

    fn lex_number(&mut self) -> Result<Option<ExprToken>, String> {
        let start = self.pos;
        let mut seen_dot = false;
        while let Some(c) = self.src[self.pos..].chars().next() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if c == '.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else if c == 'e' || c == 'E' {
                self.pos += 1;
                if let Some(sign) = self.src[self.pos..].chars().next()
                    && (sign == '+' || sign == '-')
                {
                    self.pos += 1;
                }
                while let Some(d) = self.src[self.pos..].chars().next() {
                    if d.is_ascii_digit() {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                break;
            } else {
                break;
            }
        }
        let raw = &self.src[start..self.pos];
        raw.parse::<f64>()
            .map(|v| Some(ExprToken::Num(v)))
            .map_err(|_| format!("invalid number '{raw}'"))
    }
}
