use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: Position,
    pub end: Position,
}

impl fmt::Display for Span {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.start == self.end {
            write!(formatter, "{}", self.start)
        } else {
            write!(formatter, "{} to {}", self.start, self.end)
        }
    }
}

impl Span {
    pub fn new(start: Position, end: Position) -> Self {
        Self { start, end }
    }

    pub fn consecutive(start: impl HasSpan, end: impl HasSpan) -> Span {
        Span::new(start.span().start, end.span().end)
    }

    pub fn substr<'a>(&self, s: &'a str) -> &'a str {
        &s[self.start.byte..=self.end.byte]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    // Byte index (0-indexed)
    pub byte: usize,
    // Line index (1-indexed)
    pub line: usize,
    // Column index (1-indexed) with newline characters (`\r`, `\n`, `\r\n`)
    // occupy one character at the end of the line
    pub col: usize,
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

impl Position {
    pub fn new(byte: usize, line: usize, column: usize) -> Self {
        Self {
            byte,
            line,
            col: column,
        }
    }

    // pub fn start() -> Self {
    //     Self {
    //         byte: 0,
    //         line: 1,
    //         col: 1,
    //     }
    // }
}

impl Default for Position {
    fn default() -> Self {
        Position::new(0, 1, 1)
    }
}

pub trait HasSpan {
    fn span(&self) -> Span;
}

impl<T: HasSpan> HasSpan for Box<T> {
    fn span(&self) -> Span {
        (**self).span()
    }
}

impl<T: HasSpan> HasSpan for &T {
    fn span(&self) -> Span {
        (*self).span()
    }
}

impl HasSpan for Span {
    fn span(&self) -> Span {
        *self
    }
}
