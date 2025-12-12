use super::cursor::InputCursor;
use super::span::{HasSpan, Span};
use super::token::Token;
use super::token::{CommentKind, NumberLiteral, StringLiteralKind, Symbol, TokenInner};
use std::borrow::Cow;
use std::fmt;

#[derive(Debug, Clone)]
pub struct LexError<'e> {
    span: Span,
    inner: LexErrorInner<'e>,
}

impl fmt::Display for LexError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.inner)
    }
}

impl std::error::Error for LexError<'_> {}

impl HasSpan for LexError<'_> {
    fn span(&self) -> Span {
        self.span
    }
}

#[derive(Debug, Clone)]
pub enum LexErrorInner<'e> {
    UnexpectedEOF,
    UnrecognizedCharacter(char),
    UnescapedNewline,
    UnclosedString,
    UnclosedLongString,
    UnknownEscape,
    Utf8CodepointTooLarge,
    InvalidUTF8Codepoint,
    DoesntFitIntoByte,
    ExpectedExponent,
    ExponentTooLarge(&'e str),
    ExpectedDigit,
    ExpectedHexDigit,
    Expected2HexDigits,
    ExpectedUpTo3Digits,
    ExpectedChar(char),
}

impl fmt::Display for LexErrorInner<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::UnexpectedEOF => "Unexpected end of line".into(),
            Self::UnrecognizedCharacter(c) => format!("Unrecognized charactor: {}", c),
            Self::UnescapedNewline => format!("Unescaped newline"),
            Self::UnclosedString => format!("Unclosed string"),
            Self::UnclosedLongString => format!("Unclosed long string"),
            Self::UnknownEscape => format!("Unknown escape"),
            Self::Utf8CodepointTooLarge => format!("UTF-8 codepoint too large to fit into 32 bits"),
            Self::InvalidUTF8Codepoint => format!("Invalid UTF-8 codepoint"),
            Self::DoesntFitIntoByte => format!("String decimal escape doesn't fit into a byte"),
            Self::ExpectedExponent => format!("Expected exponential"),
            Self::ExponentTooLarge(s) => format!("Exponential too large: {}", s),
            Self::ExpectedDigit => format!("Exponential a digit but found"),
            Self::ExpectedHexDigit => format!("Expect a hexdecimal digit"),
            Self::Expected2HexDigits => format!("Expect 2 hexdecimal digits"),
            Self::ExpectedUpTo3Digits => format!("Expect up to 3 decimal digits"),
            Self::ExpectedChar(c) => format!("Expect a character: {}", c),
        };
        write!(f, "{}", s)
    }
}

type LexResult<'a> = Result<TokenInner<'a>, LexError<'a>>;

#[derive(Debug)]
pub struct Lexer<'a> {
    cursor: InputCursor<'a>,
    finished: bool,
    eof: bool,
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Result<Token<'a>, LexError<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.finished {
            return None;
        }

        let start = self.cursor.pos();

        if self.cursor.peek().is_none() {
            return if !self.eof {
                self.eof = true;
                let pos = self.cursor.pos();

                Some(Ok(Token::new(TokenInner::EOF, Span::new(pos, pos))))
            } else {
                None
            };
        }

        let value = match self.cursor.peek()? {
            c if is_whitespace(c) => {
                // SAFETY: consume_while returns [`None`] when head of sequence do not
                // satisfy predicate ([`is_whitespace`]). However this is guaranteed by
                // match guard already.
                let whitespace = self.cursor.consume_while(is_whitespace).unwrap();
                Ok(TokenInner::WhiteSpace(whitespace))
            }
            '0'..='9' => self.scan_number(),
            '.' if self.cursor.peek_nth(1).is_some_and(is_digit) => self.scan_number(),
            '\'' | '"' => self.scan_short_string(),
            '-' if self.cursor.starts_with("--") => self.scan_comment(),
            '[' if self.cursor.starts_with("[[") || self.cursor.starts_with("[=") => {
                self.scan_long_string()
            }
            c => {
                if is_ident_start(c) {
                    self.scan_ident_or_kword()
                } else if let Some((symbol, len)) = Symbol::parse_symbol(self.cursor.remaining()) {
                    self.cursor.skip_n(len);
                    Ok(TokenInner::Symbol(symbol))
                } else {
                    Err(LexError {
                        span: Span::new(start, self.cursor.pos()),
                        inner: LexErrorInner::UnrecognizedCharacter(c),
                    })
                }
            }
        };

        let token = value.map(|t| Token::new(t, Span::new(start, self.cursor.prev_pos())));
        if token.is_err() {
            self.finished = true;
        }
        Some(token)
    }
}

impl<'a> Lexer<'a> {
    pub fn new(cursor: InputCursor<'a>) -> Self {
        Lexer {
            cursor,
            finished: false,
            eof: false,
        }
    }

    pub fn cursor(&self) -> &InputCursor<'_> {
        &self.cursor
    }

    fn scan_number(&mut self) -> LexResult<'a> {
        macro_rules! end {
            () => {
                self.cursor.pos()
            };
        }
        let start = self.cursor.pos();

        let hex = self
            .cursor
            .consume_n_if(2, |s| s == "0x" || s == "0X")
            .is_some();
        let predicate = if hex { is_hex_digit } else { is_digit };

        let int_part = self.cursor.consume_while(predicate);

        let frac_part = if self.cursor.consume_n_if(1, |c| c == ".").is_some() {
            self.cursor.consume_while(predicate).or(Some(""))
        } else {
            None
        };

        // Hex use `p` while decimal use `e`
        let is_exp_char = |c| (hex && c == 'p') || (!hex && c == 'e');
        let exp_part = if self.cursor.consume_if(is_exp_char).is_some() {
            let sign = self.cursor.consume_if(|c| c == '+' || c == '-');
            let exponent = self
                .cursor
                .consume_while(is_digit)
                .ok_or_else(|| LexError {
                    span: Span::new(start, end!()),
                    inner: LexErrorInner::ExpectedExponent,
                })?;

            let exponent = exponent.parse::<i64>().map_err(|_| LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::ExponentTooLarge(exponent),
            })?;

            let exponent = if let Some('-') = sign {
                -exponent
            } else {
                exponent
            };

            // Some(exponent as f64)
            Some(exponent)
        } else {
            None
        };

        match (int_part, frac_part) {
            (None, None) => Err(LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::ExpectedDigit,
            }),
            _ => Ok(TokenInner::Number(parse_number_literal(
                hex, int_part, frac_part, exp_part,
            ))),
        }
    }

    fn scan_short_string(&mut self) -> LexResult<'a> {
        macro_rules! end {
            () => {
                self.cursor.pos()
            };
        }

        let quote = self.cursor.next().unwrap();
        let mut s = Cow::from(&[] as &[u8]);
        let mut terminated = false;
        let mut buf = [0; 4]; // For scanning Lua UTF-8

        let start = self.cursor.pos();

        while let Some(c) = self.cursor.next() {
            if c == quote {
                terminated = true;
                break;
            }

            if is_newline(c) {
                return Err(LexError {
                    span: Span::new(start, end!()),
                    inner: LexErrorInner::UnescapedNewline,
                });
            }

            // Escaping
            if c == '\\' {
                self.parse_string_escape(s.to_mut())?;
            } else if let Cow::Borrowed(ref mut string) = s {
                let substr_end = self.cursor.pos();
                *string = self.cursor.substr(start..substr_end).as_bytes();
            } else {
                s.to_mut()
                    .extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }

        if !terminated {
            return Err(LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::UnclosedString,
            });
        }

        let kind = match quote {
            '\'' => StringLiteralKind::SingleQuoted,
            '"' => StringLiteralKind::DoubleQuoted,
            // SAFETY: caller guarantees `quote` being `'` or `"`
            _ => unreachable!(),
        };

        Ok(TokenInner::String { decoded: s, kind })
    }

    fn scan_long_string(&mut self) -> LexResult<'a> {
        let (level, s) = self.scan_long_bracket(true)?;

        let s = match s {
            Cow::Borrowed(v) => Cow::Borrowed(v.as_bytes()),
            Cow::Owned(v) => Cow::Owned(v.as_bytes().to_owned()),
        };

        Ok(TokenInner::String {
            decoded: s,
            kind: StringLiteralKind::Bracketed { level },
        })
    }

    fn scan_comment(&mut self) -> LexResult<'a> {
        let comment_start = self.cursor.consume_n(2);
        assert_eq!(comment_start, "--");

        let mut long_comment = false;

        if let Some('[') = self.cursor.peek() {
            let mut i = 1;

            while let Some('=') = self.cursor.peek_nth(i) {
                i += 1;
            }

            if let Some('[') = self.cursor.peek_nth(i) {
                long_comment = true;
            }
        }

        if long_comment {
            let (level, value) = self.scan_long_bracket(false)?;
            let value = match value {
                Cow::Borrowed(v) => v,
                _ => panic!("long comments are supposed to stay immutable"),
            };
            Ok(TokenInner::Comment {
                raw: value,
                kind: CommentKind::Long { level },
            })
        } else {
            let value = self.cursor.consume_while(|c| !is_newline(c)).unwrap_or("");
            Ok(TokenInner::Comment {
                raw: value,
                kind: CommentKind::Short,
            })
        }
    }

    fn scan_ident_or_kword(&mut self) -> LexResult<'a> {
        // SAFETY: caller of this function ([`Lexer::next`]) assure that current
        // cursor is pointing to a character satisfying [`is_ident_start`], which
        // imply [`is_ident_else`], so [`consume_while`] here will always return
        // valid [`Some`] value
        let word = self.cursor.consume_while(is_ident_else).unwrap();
        if let Some(&v) = Symbol::LUA_SYMBOLS.get(word) {
            Ok(TokenInner::Symbol(v))
        } else {
            Ok(TokenInner::Identifier(word))
        }
    }

    fn parse_string_escape<'e>(&mut self, s: &mut Vec<u8>) -> Result<(), LexError<'e>> {
        let start = self.cursor.pos();
        macro_rules! end {
            () => {
                self.cursor.pos()
            };
        }
        let peeked = self.cursor.peek();
        if peeked.is_none() {
            return Err(LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::UnexpectedEOF,
            });
        }
        // SAFETY: `peeked` is asserted to be Some(...) here
        let c = peeked.unwrap();

        match c {
            'z' => {
                self.cursor.next(); // consume 'z'
                self.cursor.consume_while(is_whitespace); // consume all trailing whitespaces
            }
            'x' => {
                self.cursor.next(); // consume 'x'
                self.parse_hex_escape(s)?
            }
            'u' => {
                self.cursor.next(); // consume 'u'
                self.parse_utf8_escape(s)?
            }
            c if c.is_ascii_digit() => self.parse_dec_escape(s)?,
            _ => {
                self.cursor.next();
                let special_char = match c {
                    // BEL
                    'a' => b'\x07',
                    // BS (backspace)
                    'b' => b'\x08',
                    // FF (form feed)
                    'f' => b'\x0c',
                    'n' => b'\n',
                    'r' => b'\r',
                    't' => b'\t',
                    // VT (vertical tabulation)
                    'v' => b'\x0b',
                    '\\' => b'\\',
                    '"' => b'"',
                    '\'' => b'\'',
                    '\n' => b'\n',
                    _ => {
                        return Err(LexError {
                            span: Span::new(start, end!()),
                            inner: LexErrorInner::UnknownEscape,
                        });
                    }
                };
                s.push(special_char);
            }
        }

        Ok(())
    }

    fn parse_hex_escape<'e>(&mut self, s: &mut Vec<u8>) -> Result<(), LexError<'e>> {
        let start = self.cursor.pos();
        macro_rules! end {
            () => {
                self.cursor.pos()
            };
        }
        if let Some(hex) = self.cursor.consume_n_if(2, |s| s.chars().all(is_hex_digit)) {
            let byte = u8::from_str_radix(hex, 16).unwrap();
            s.push(byte);
            Ok(())
        } else {
            Err(LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::Expected2HexDigits,
            })
        }
    }

    fn parse_dec_escape<'e>(&mut self, s: &mut Vec<u8>) -> Result<(), LexError<'e>> {
        let start = self.cursor.pos();
        macro_rules! end {
            () => {
                self.cursor.pos()
            };
        }
        if let Some(dec) = self.cursor.consume_first_n_while(3, is_digit) {
            let byte = dec.parse::<u8>().map_err(|_| LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::DoesntFitIntoByte,
            })?;

            s.push(byte);

            Ok(())
        } else {
            Err(LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::ExpectedUpTo3Digits,
            })
        }
    }

    fn parse_utf8_escape<'e>(&mut self, s: &mut Vec<u8>) -> Result<(), LexError<'e>> {
        let start = self.cursor.pos();
        macro_rules! end {
            () => {
                self.cursor.pos()
            };
        }

        self.cursor
            .consume_if(|c| c == '{')
            .ok_or_else(|| LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::ExpectedChar('{'),
            })?;

        let hex = self
            .cursor
            .consume_while(is_hex_digit)
            .ok_or_else(|| LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::ExpectedHexDigit,
            })?;

        // #[allow(clippy::unreadable_literal)]
        let value = u32::from_str_radix(hex, 16)
            .map_err(|_| ())
            .and_then(|v| if v > 0x10ffff { Err(()) } else { Ok(v) })
            .map_err(|_| LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::Utf8CodepointTooLarge,
            })?;

        self.cursor
            .consume_if(|c| c == '}')
            .ok_or_else(|| LexError {
                span: Span::new(start, end!()),
                inner: LexErrorInner::ExpectedChar('}'),
            })?;

        let mut buf = [0; 4];

        let len = lua_utf8ish_encode(value, &mut buf).map_err(|inner| LexError {
            span: Span::new(start, end!()),
            inner,
        })?;

        s.extend_from_slice(&buf[..len]);

        Ok(())
    }

    fn scan_long_bracket<'e>(
        &mut self,
        coerce_newlines: bool,
    ) -> Result<(usize, Cow<'a, str>), LexError<'e>> {
        let start_err = self.cursor.pos();
        macro_rules! end {
            () => {
                self.cursor.pos()
            };
        }

        let c = self.cursor.next(); // Consume '['
        debug_assert_eq!(c, Some('['));
        let level = self.cursor.consume_while(|c| c == '=').unwrap_or("").len();

        self.cursor
            .consume_if(|c| c == '[')
            .ok_or_else(|| LexError {
                span: Span::new(start_err, end!()),
                inner: LexErrorInner::ExpectedChar('['),
            })?;

        let mut s = Cow::from("");
        let mut handled_newline = false;

        if coerce_newlines {
            // skip the first newline immediately following the opening bracket
            if self.cursor.starts_with("\r\n") {
                self.cursor.skip_n(2);
            } else if self.cursor.starts_with("\r") || self.cursor.starts_with("\n") {
                self.cursor.next();
            }
        }

        let start = self.cursor.pos();

        while let Some(c) = self.cursor.next() {
            match c {
                ']' if self
                    .cursor
                    .remaining()
                    .chars()
                    .take(level)
                    .all(|c| c == '=')
                    && self.cursor.remaining().chars().nth(level) == Some(']') =>
                {
                    self.cursor.skip_n(level + 1);

                    return Ok((level, s));
                }
                '\r' | '\n' if handled_newline => handled_newline = false,
                '\r' | '\n'
                    if coerce_newlines
                        && (self.cursor.starts_with("\r\n") || self.cursor.starts_with("\n\r")) =>
                {
                    handled_newline = true;
                    s = Cow::from(s.into_owned());
                    s.to_mut().push('\n');
                }
                _ => {
                    if let Cow::Borrowed(ref mut s) = s {
                        *s = &self.cursor.substr(start..self.cursor.pos());
                    } else {
                        s.to_mut().push(c);
                    }
                }
            }
        }

        Err(LexError {
            span: Span::new(start_err, end!()),
            inner: LexErrorInner::UnclosedLongString,
        })
    }
}

fn is_whitespace(c: char) -> bool {
    c == ' ' || c == '\r' || c == '\n' || c == '\t'
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_hex_digit(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='f' | 'A'..='F')
}

fn is_ident_start(c: char) -> bool {
    matches!(c, 'a'..='z' | 'A'..='Z' | '_')
}

fn is_ident_else(c: char) -> bool {
    is_ident_start(c) || is_digit(c)
}

fn is_newline(c: char) -> bool {
    c == '\n' || c == '\r'
}

/// Lua's UTF-8 escape sequence allows invalid UTF-8 codepoints that Rust doesn't.
/// Code point <-> UTF-8 conversion
///
/// First code point | Last code point |  Byte 1  |  Byte 2  |  Byte 3  |  Byte 4  |
/// -----------------|-----------------|----------|----------|----------|----------|
/// U+0000           | U+007F          | 0yyyzzzz |          |          |          |
/// U+0080           | U+07FF          | 110xxxyy | 10yyzzzz |          |          |
/// U+0800           | U+FFFF          | 1110wwww | 10xxxxyy | 10yyzzzz |          |
/// U+010000         | U+10FFFF        | 11110uvv | 10vvwwww | 10xxxxyy | 10yyzzzz |
fn lua_utf8ish_encode<'a, 'b>(c: u32, buf: &'a mut [u8]) -> Result<usize, LexErrorInner<'b>> {
    match c {
        // ASCII: 1 byte
        0x00..=0x7f => {
            buf[0] = c as u8;
            Ok(1)
        }
        // Other spelling lang letters: 2 bytes
        0x0080..=0x7ff => {
            buf[0] = ((0b110 << 5) | (c >> 6)) as u8;
            buf[1] = ((0b10 << 6) | (c & 0x3f)) as u8;

            Ok(2)
        }
        0x800..=0xffff => {
            buf[0] = ((0b1110 << 4) | (c >> 12)) as u8;
            buf[1] = ((0b10 << 6) | ((c >> 6) & 0x3f)) as u8;
            buf[2] = ((0b10 << 6) | (c & 0x3f)) as u8;
            Ok(3)
        }
        0x10000..=0x10ffff => {
            buf[0] = ((0b11110 << 3) | (c >> 18)) as u8;
            buf[1] = ((0b10 << 6) | ((c >> 12) & 0x3f)) as u8;
            buf[2] = ((0b10 << 6) | ((c >> 6) & 0x3f)) as u8;
            buf[3] = ((0b10 << 6) | (c & 0x3f)) as u8;

            Ok(4)
        }
        _ => Err(LexErrorInner::InvalidUTF8Codepoint),
    }
}

fn parse_number_literal<'a>(
    hex: bool,
    int_part: Option<&'a str>,
    frac_part: Option<&'a str>,
    exp_part: Option<i64>,
) -> NumberLiteral {
    let radix = if hex { 16 } else { 10 };

    // Only integer part provided
    if let (Some(i), None, None) = (int_part, frac_part, exp_part) {
        let int = if hex {
            // NOTE: is this wrapping around?
            u64::from_str_radix(&i[..16.min(i.len())], radix).map(|i| i as i64)
        } else {
            i64::from_str_radix(i, radix)
        };

        if let Ok(int) = int {
            return NumberLiteral::Integer(int);
        }
    }

    // Some problem using Rust builtin parse methods
    let mut value: f64 = if let Some(i) = int_part {
        i.chars().fold(0f64, |acc, c| {
            acc * (radix as f64) + (c.to_digit(radix).unwrap() as f64)
        })
    } else {
        0f64
    };

    // Fraction part provided
    if let Some(f) = frac_part {
        value += f.chars().rfold(0f64, |acc, c| {
            (acc + (c.to_digit(radix).unwrap() as f64)) / (radix as f64)
        });
    }

    if let Some(exponent) = exp_part {
        let exponent = exponent as f64;
        if hex {
            value *= 2f64.powf(exponent);
        } else {
            value *= 10f64.powf(exponent);
        }
    }

    NumberLiteral::Float(value)
}
