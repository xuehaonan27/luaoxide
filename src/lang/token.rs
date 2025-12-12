use crate::lang::span::HasSpan;

use super::span::Span;
use std::{borrow::Cow, fmt};

#[derive(Debug, Clone)]
pub struct Token<'a> {
    pub inner: TokenInner<'a>,
    pub span: Span,
}

impl<'a> Token<'a> {
    pub fn new(inner: TokenInner<'a>, span: Span) -> Self {
        Self { inner, span }
    }

    pub fn inner(&self) -> &TokenInner<'a> {
        &self.inner
    }
}

impl<'a> HasSpan for Token<'a> {
    fn span(&self) -> Span {
        self.span
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenInner<'a> {
    WhiteSpace(&'a str),
    Comment {
        raw: &'a str,
        kind: CommentKind,
    },
    Symbol(Symbol),
    Identifier(&'a str),
    Number(NumberLiteral),
    // It's better define Lua string as CoW of bytes because Rust define String as valid UTF-8 encoded.
    // All escapes are decoded by the lexer.
    String {
        decoded: Cow<'a, [u8]>,
        kind: StringLiteralKind,
    },
    EOF, // End of the file
}

impl<'a> TokenInner<'a> {
    pub fn is_trivial(&self) -> bool {
        matches!(self, TokenInner::WhiteSpace(_) | TokenInner::Comment { .. })
    }
}

impl<'a> fmt::Display for TokenInner<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WhiteSpace(_) => write!(f, "Whitespace"),
            Self::Comment { raw, kind } => write!(
                f,
                "{}({})",
                match kind {
                    CommentKind::Long { level } => format!("LongComment({})", level),
                    CommentKind::Short => "ShortComment".into(),
                },
                raw
            ),
            Self::Symbol(s) => write!(f, "Symbol({})", s.as_str()),
            Self::Identifier(s) => write!(f, "Ident({})", s),
            Self::Number(n) => write!(f, "Number({})", n),
            Self::String { decoded, kind } => write!(
                f,
                "{}({})",
                match kind {
                    StringLiteralKind::Bracketed { level } => format!("BracketedString({})", level),
                    StringLiteralKind::DoubleQuoted => "DoubleQuoted".into(),
                    StringLiteralKind::SingleQuoted => "SingleQuoted".into(),
                },
                String::from_utf8_lossy(decoded),
            ),
            Self::EOF => write!(f, "EOF"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum NumberLiteral {
    Float(f64),
    Integer(i64),
}

impl fmt::Display for NumberLiteral {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NumberLiteral::Float(x) => write!(f, "{}", x),
            NumberLiteral::Integer(x) => write!(f, "{}", x),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringLiteralKind {
    /// A long string enclosed in long brackets (`[==[ ... ]==]`)
    Bracketed { level: usize },
    /// A short string enclosed by single quote (`'...'`)
    SingleQuoted,
    /// A short string enclosed by double quote (`"..."`)
    DoubleQuoted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentKind {
    /// A short comment to the end of line (`-- ...`)
    Short,
    /// A long comment enclosed in long brackets (`--[==[ ... ]==]`)
    Long { level: usize },
}

// Match longest candidate
const LUA_SYMBOL_LENGTHS: [usize; 7] = [8, 6, 5, 4, 3, 2, 1];

macro_rules! define_symbols {
    ($( $group:ident: { $($string:literal => $name:ident,)+ }, )*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Symbol {
            $( $( $name, )+ )*
        }

        #[derive(Debug, Clone, Copy, PartialEq, Eq, )]
        pub enum SymbolGroup {
            $( $group, )*
        }

        impl Symbol {
            pub const LUA_SYMBOLS: phf::Map<&'static str, Self> = phf::phf_map! {
                $( $($string => Self::$name,)+ )*
            };

            pub fn parse_symbol(input: &str) -> Option<(Symbol, usize)> {
                // Match longest candidate
                for &len in LUA_SYMBOL_LENGTHS.iter() {
                    let symbol = input.get(0..len).and_then(|start| Self::LUA_SYMBOLS.get(start));
                    if let Some(&v) = symbol {
                        return Some((v, len));
                    }
                }
                None
            }

            pub fn as_str(&self) -> &'static str {
                match self {
                    $( $( Self::$name => $string, )+ )*
                }
            }

            pub fn group(self) -> SymbolGroup {
                match self {
                    $(
                        $( Self::$name => SymbolGroup::$group, )+
                    )*
                }
            }
        }
    };
}

define_symbols!(
    Keyword: {
        "and" => And,
        "break" => Break,
        "do" => Do,
        "else" => Else,
        "elseif" => ElseIf,
        "end" => End,
        "for" => For,
        "function" => Function,
        "goto" => Goto,
        "if" => If,
        "in" => In,
        "local" => Local,
        "not" => Not,
        "or" => Or,
        "repeat" => Repeat,
        "return" => Return,
        "then" => Then,
        "until" => Until,
        "while" => While,
    },

    Value: {
        "false" => False,
        "nil" => Nil,
        "true" => True,
    },

    Operator: {
        "+" => Add,
        "-" => Sub,
        "*" => Mul,
        "/" => Div,
        "%" => Mod,
        "^" => Pow,
        "#" => Len,
        "&" => BitAnd,
        "~" => Tilde, // This is used as BitXor (in binary operation) and BitNot (in unary operation)
        "|" => BitOr,
        "<<" => ShiftL,
        ">>" => ShiftR,
        "//" => IntDiv,

        "==" => Eq,
        "~=" => Ne,
        "<=" => Le,
        ">=" => Ge,
        "<" => Lt,
        ">" => Gt,
        "=" => Assign,
        "(" => LParen,
        ")" => RParen,
        "{" => LBrace,
        "}" => RBrace,
        "[" => LBracket,
        "]" => RBracket,
        "::" => DoubleColon,
        ";" => SemiColon,
        ":" => Colon,
        "," => Comma,
        "." => Dot,
        ".." => Concat,
        "..." => Dots,
    },
);
