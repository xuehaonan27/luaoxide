use std::ops::{Bound, RangeBounds};
use std::str::Chars;

use crate::lang::span::Position;

#[derive(Debug)]
pub struct InputCursor<'a> {
    input: &'a str,
    iter: Chars<'a>,
    pos: Position,
    prev_pos: Option<Position>,
    newline: bool,
    // For handling `\r\n`
    keep_column: bool,
    eof: bool,
}

impl<'a> InputCursor<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input,
            iter: input.chars(),
            pos: Position::default(),
            prev_pos: None,
            newline: false,
            keep_column: false,
            eof: false,
        }
    }

    fn iter_clone(&self) -> Chars<'a> {
        self.iter.clone()
    }

    /// Peek the `n`th character after the cursor without advancing the cursor.
    pub fn peek_nth(&self, n: usize) -> Option<char> {
        self.iter_clone().nth(n)
    }

    /// Peek the next character. Equivalent to `peek_nth(0)`.
    pub fn peek(&self) -> Option<char> {
        self.peek_nth(0)
    }

    /// Returns the position of the following character.
    pub fn pos(&self) -> Position {
        if self.newline {
            // When cursor is at the `\n` at the end of line, we consider current position
            // is at the beginning of new line, just like what we see in editors everyday.
            Position::new(self.pos.byte, self.pos.line + 1, 1)
        } else if self.keep_column {
            Position::new(self.pos.byte, self.pos.line, self.pos.col - 1)
        } else {
            self.pos
        }
    }

    pub fn pos_without_newline(&self) -> Position {
        self.pos
    }

    pub fn prev_pos(&self) -> Position {
        self.prev_pos.unwrap_or_else(|| Position::new(0, 1, 1))
    }

    pub fn remaining(&self) -> &'a str {
        self.iter.as_str()
    }

    pub fn substr<I>(&self, range: I) -> &'a str
    where
        I: RangeBounds<Position>,
    {
        let char_len_at = |b: usize| {
            self.input[b..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(0)
        };

        let start = match range.start_bound() {
            Bound::Included(pos) => Bound::Included(pos.byte),
            Bound::Excluded(pos) => Bound::Included(pos.byte + char_len_at(pos.byte)),
            Bound::Unbounded => Bound::Unbounded,
        };

        let end = match range.end_bound() {
            Bound::Included(pos) => Bound::Excluded(pos.byte + char_len_at(pos.byte)),
            Bound::Excluded(pos) => Bound::Excluded(pos.byte),
            Bound::Unbounded => Bound::Unbounded,
        };

        match (start, end) {
            (Bound::Included(s), Bound::Excluded(e)) => &self.input[s..e],
            (Bound::Included(s), Bound::Unbounded) => &self.input[s..],
            (Bound::Unbounded, Bound::Excluded(e)) => &self.input[..e],
            (Bound::Unbounded, Bound::Unbounded) => &self.input[..],
            _ => unreachable!(),
        }
    }

    /// Advance the cursor by `n` characters
    pub fn skip_n(&mut self, n: usize) {
        for _ in 0..n {
            self.next();
        }
    }

    pub fn consume_n(&mut self, n: usize) -> &'a str {
        let start = self.pos();
        self.skip_n(n);
        let end = self.pos();

        self.substr(start..end)
    }

    pub fn consume_n_if<P>(&mut self, n: usize, predicate: P) -> Option<&'a str>
    where
        P: FnOnce(&str) -> bool,
    {
        let took_n = self.iter_clone().take(n);
        let actually_consumed_chars = took_n.clone().count();
        let actually_consumed_utf8: usize = took_n.map(char::len_utf8).sum();
        let start = self.pos();
        let s = &self.remaining()[..actually_consumed_utf8];

        if actually_consumed_chars == n && predicate(s) {
            self.skip_n(n);
            Some(&self.substr(start..self.pos()))
        } else {
            None
        }
    }

    pub fn consume_if<P>(&mut self, predicate: P) -> Option<char>
    where
        P: FnOnce(char) -> bool,
    {
        if predicate(self.peek()?) {
            self.next()
        } else {
            None
        }
    }

    pub fn consume_while<P>(&mut self, mut predicate: P) -> Option<&'a str>
    where
        P: FnMut(char) -> bool,
    {
        let n = self.iter_clone().take_while(|&c| predicate(c)).count();
        if n == 0 {
            return None;
        }
        let start = self.pos();
        self.skip_n(n);
        Some(self.substr(start..self.pos()))
    }

    pub fn consume_first_n_while<P>(&mut self, n: usize, mut predicate: P) -> Option<&'a str>
    where
        P: FnMut(char) -> bool,
    {
        let n = self
            .iter_clone()
            .take_while(|&c| predicate(c))
            .take(n)
            .count();
        if n == 0 {
            return None;
        }
        let start = self.pos();
        self.skip_n(n);
        Some(self.substr(start..self.pos()))
    }

    pub fn starts_with(&self, s: &str) -> bool {
        self.remaining().starts_with(s)
    }

    /// Skips the characters until the next line. Returns the position of the character PRECEDING
    /// the line terminator (`\r`, `\n`, `\r\n`, `\n\r`).
    /// Very useful when dealing with short comments.
    pub fn skip_to_eol_and_cancel_newline(&mut self) -> Position {
        self.consume_while(|c| c != '\r' && c != '\n');
        // let end_pos = self.prev_pos();
        let end_pos = self.pos();

        if self
            .consume_n_if(2, |s| s == "\r\n" || s == "\n\r")
            .is_none()
        {
            self.consume_if(|s| s == '\r' || s == '\n');
        }

        end_pos
    }
}

impl<'a> Iterator for InputCursor<'a> {
    type Item = char;

    fn next(&mut self) -> Option<Self::Item> {
        let c = self.iter.next();

        // if self.eof {
        //     assert!(c.is_none());
        //     return None;
        // }

        self.prev_pos.replace(self.pos());
        self.pos.byte += if let Some(c) = c { c.len_utf8() } else { 0 };

        if !self.eof {
            if self.newline {
                self.pos.line += 1;
                self.pos.col = 1;
                self.newline = false;
            }

            if self.keep_column {
                self.keep_column = false;
            } else {
                self.pos.col += 1;
            }
        }

        if c.is_none() {
            self.eof = true;
        }

        let c = c?;

        match c {
            '\r' => match self.peek() {
                Some('\n') => self.keep_column = true,
                _ => self.newline = true,
            },
            '\n' => self.newline = true,
            // _ => match (self.peek_nth(0), self.peek_nth(1)) {
            //     (Some('\r'), Some('\n')) => self.keep_column = true,
            //     _ => (),
            // }
            _ => (),
        }

        Some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_peek_nth() {
        let mut cursor = InputCursor::new("hello world!");
        assert_eq!(cursor.peek_nth(0), Some('h'));
        assert_eq!(cursor.peek_nth(1), Some('e'));
        assert_eq!(cursor.peek_nth(11), Some('!'));
        assert_eq!(cursor.peek_nth(12), None);
        assert_eq!(cursor.next(), Some('h'));
        assert_eq!(cursor.next(), Some('e'));

        let mut cursor = InputCursor::new("你好，世界！");
        assert_eq!(cursor.peek_nth(0), Some('你'));
        assert_eq!(cursor.peek_nth(3), Some('世'));
        assert_eq!(cursor.peek_nth(6), None);
        assert_eq!(cursor.next(), Some('你'));
        assert_eq!(cursor.next(), Some('好'));
    }

    #[test]
    fn test_peek() {
        let mut cursor = InputCursor::new("hello world!");
        assert_eq!(cursor.peek(), Some('h'));
        assert_eq!(cursor.peek(), cursor.peek_nth(0));
        assert_eq!(cursor.next(), Some('h'));

        let mut cursor = InputCursor::new("你好，世界！");
        assert_eq!(cursor.peek(), Some('你'));
        assert_eq!(cursor.peek(), cursor.peek_nth(0));
        assert_eq!(cursor.next(), Some('你'));
    }

    #[test]
    fn test_pos() {
        let mut cursor = InputCursor::new("hello\nworld");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        cursor.skip_n(5);
        assert_eq!(cursor.pos(), Position::new(5, 1, 6));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos(), Position::new(6, 2, 1));

        let mut cursor = InputCursor::new("hello\r\nworld");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        cursor.skip_n(5);
        assert_eq!(cursor.pos(), Position::new(5, 1, 6));
        assert_eq!(cursor.next(), Some('\r'));
        // Note this is an intermediate state of cursor.
        // We tend to change to a newline but not there yet.
        assert_eq!(cursor.pos(), Position::new(6, 1, 6));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos(), Position::new(7, 2, 1));
        assert_eq!(cursor.next(), Some('w'));

        let mut cursor = InputCursor::new("你好\r\n世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        cursor.skip_n(2);
        // Chinese character is encoded into 3 bytes in UTF-8
        assert_eq!(cursor.pos(), Position::new(6, 1, 3));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos(), Position::new(7, 1, 3));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos(), Position::new(8, 2, 1));

        let mut cursor = InputCursor::new("\n\n世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos(), Position::new(1, 2, 1));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos(), Position::new(2, 3, 1));

        let mut cursor = InputCursor::new("\r\n\r\n世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos(), Position::new(1, 1, 1));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos(), Position::new(2, 2, 1));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos(), Position::new(3, 2, 1));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos(), Position::new(4, 3, 1));

        let mut cursor = InputCursor::new("\r\r世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos(), Position::new(1, 2, 1));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos(), Position::new(2, 3, 1));
        assert_eq!(cursor.next(), Some('世'));
        assert_eq!(cursor.pos(), Position::new(5, 3, 2));
    }

    #[test]
    fn test_pos_without_newline() {
        let mut cursor = InputCursor::new("hello\nworld");
        assert_eq!(cursor.pos_without_newline(), Position::new(0, 1, 1));
        cursor.skip_n(5);
        assert_eq!(cursor.pos_without_newline(), Position::new(5, 1, 6));
        assert_eq!(cursor.next(), Some('\n'));
        // Column advances because do not consider newline
        assert_eq!(cursor.pos_without_newline(), Position::new(6, 1, 7));

        let mut cursor = InputCursor::new("hello\r\nworld");
        assert_eq!(cursor.pos_without_newline(), Position::new(0, 1, 1));
        cursor.skip_n(5);
        assert_eq!(cursor.pos_without_newline(), Position::new(5, 1, 6));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos_without_newline(), Position::new(6, 1, 7));
        assert_eq!(cursor.next(), Some('\n'));
        // Just a choose of LF or CRLF. Even newline not consider newline, column should not change.
        assert_eq!(cursor.pos_without_newline(), Position::new(7, 1, 7));

        let mut cursor = InputCursor::new("你好\r\n世界");
        assert_eq!(cursor.pos_without_newline(), Position::new(0, 1, 1));
        cursor.skip_n(2);
        assert_eq!(cursor.pos_without_newline(), Position::new(6, 1, 3));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos_without_newline(), Position::new(7, 1, 4));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.pos_without_newline(), Position::new(8, 1, 4));

        let mut cursor = InputCursor::new("\r\r世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos(), Position::new(1, 2, 1));
        assert_eq!(cursor.next(), Some('\r'));
        assert_eq!(cursor.pos(), Position::new(2, 3, 1));
        assert_eq!(cursor.next(), Some('世'));
        assert_eq!(cursor.pos(), Position::new(5, 3, 2));
    }

    #[test]
    fn test_prev_pos() {
        let mut cursor = InputCursor::new("hello\nworld");
        assert_eq!(cursor.prev_pos(), Position::new(0, 1, 1));
        cursor.skip_n(5);
        assert_eq!(cursor.prev_pos(), Position::new(4, 1, 5));
        assert_eq!(cursor.next(), Some('\n'));
        assert_eq!(cursor.prev_pos(), Position::new(5, 1, 6));
        assert_eq!(cursor.next(), Some('w'));
        assert_eq!(cursor.prev_pos(), Position::new(6, 2, 1));
        assert_eq!(cursor.next(), Some('o'));
        assert_eq!(cursor.prev_pos(), Position::new(7, 2, 2));
    }

    #[test]
    fn test_remaining() {
        let mut cursor = InputCursor::new("hello world");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        cursor.skip_n(6);
        assert_eq!(cursor.remaining(), "world");

        let mut cursor = InputCursor::new("你好\r\n世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        cursor.skip_n(2);
        assert_eq!(cursor.remaining(), "\r\n世界");

        let mut cursor = InputCursor::new("你好\r\n世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        cursor.skip_n(3);
        assert_eq!(cursor.remaining(), "\n世界");

        let mut cursor = InputCursor::new("你好\r\n世界");
        assert_eq!(cursor.pos(), Position::new(0, 1, 1));
        cursor.skip_n(4);
        assert_eq!(cursor.remaining(), "世界");
    }

    #[test]
    fn test_substr() {
        let mut cursor = InputCursor::new("hello world");
        let start = cursor.pos();
        assert_eq!(start, Position::new(0, 1, 1));
        cursor.skip_n(5);
        let rbegin = cursor.prev_pos();
        assert_eq!(rbegin, Position::new(4, 1, 5));
        assert_eq!(cursor.substr(start..=rbegin), "hello");
        let end = cursor.pos();
        assert_eq!(end, Position::new(5, 1, 6));
        assert_eq!(cursor.substr(start..end), "hello");

        let mut cursor = InputCursor::new("你好\r\n世界");
        let start = cursor.pos();
        assert_eq!(start, Position::new(0, 1, 1));
        cursor.skip_n(4);
        let rbegin = cursor.prev_pos();
        assert_eq!(rbegin, Position::new(7, 1, 3));
        assert_eq!(cursor.substr(start..=rbegin), "你好\r\n");
        let end = cursor.pos();
        assert_eq!(end, Position::new(8, 2, 1));
        assert_eq!(cursor.substr(start..end), "你好\r\n");
    }

    #[test]
    fn test_skip_n() {
        let mut cursor = InputCursor::new("hello world");
        cursor.skip_n(6);
        assert_eq!(cursor.remaining(), "world");

        let mut cursor = InputCursor::new("你好\r\n世界");
        cursor.skip_n(2);
        assert_eq!(cursor.remaining(), "\r\n世界");

        let mut cursor = InputCursor::new("你好\r\n世界");
        cursor.skip_n(3);
        assert_eq!(cursor.remaining(), "\n世界");

        let mut cursor = InputCursor::new("你好\r\n世界");
        cursor.skip_n(4);
        assert_eq!(cursor.remaining(), "世界");
    }

    #[test]
    fn test_consume_n() {
        let mut cursor = InputCursor::new("hello world");
        let s = cursor.consume_n(5);
        assert_eq!(s, "hello");
        assert_eq!(cursor.remaining(), " world");

        let mut cursor = InputCursor::new("你好\r\n世界");
        let s = cursor.consume_n(3);
        assert_eq!(s, "你好\r");
        assert_eq!(cursor.remaining(), "\n世界");
    }

    #[test]
    fn test_consume_n_if() {
        let mut cursor = InputCursor::new("hello world!");
        assert_eq!(
            cursor.consume_n_if(5, |s| s.chars().all(|c| c.is_ascii_alphanumeric())),
            Some("hello")
        );
        assert_eq!(cursor.remaining(), " world!");
        // Because of whitespace ` `
        assert_eq!(
            cursor.consume_n_if(5, |s| s.chars().all(|c| c.is_ascii_alphanumeric())),
            None
        );
        assert_eq!(cursor.remaining(), " world!");
        // Because of exceeded length
        assert_eq!(cursor.consume_n_if(100, |_| true), None);
        assert_eq!(cursor.remaining(), " world!");
        assert_eq!(cursor.consume_n_if(7, |_| true), Some(" world!"));
        assert_eq!(cursor.remaining(), "");
    }

    #[test]
    fn test_consume_if() {
        let mut cursor = InputCursor::new("hello world!");
        assert_eq!(cursor.consume_if(|c| c.is_ascii_alphanumeric()), Some('h'));
        assert_eq!(cursor.consume_if(|c| c == ' '), None);

        let mut cursor = InputCursor::new("你好\r\n世界!");
        assert_eq!(cursor.consume_if(|c| c.is_alphanumeric()), Some('你'));
        assert_eq!(cursor.consume_if(|c| c.is_alphanumeric()), Some('好'));
        assert_eq!(cursor.consume_if(|c| c.is_alphanumeric()), None);
    }

    #[test]
    fn test_consume_while() {
        let mut cursor = InputCursor::new("hello\nworld!");
        assert_eq!(cursor.consume_while(|c| c != '\n'), Some("hello"));
        assert_eq!(cursor.consume_while(|c| c != '\n'), None);
        assert_eq!(cursor.next(), Some('\n'));

        let mut cursor = InputCursor::new("你好\r\n世界!");
        assert_eq!(cursor.consume_while(|c| c != '\r'), Some("你好"));
        assert_eq!(cursor.consume_while(|c| c != '\r'), None);
        assert_eq!(cursor.next(), Some('\r'));
    }

    #[test]
    fn test_consume_first_n_while() {
        let mut cursor = InputCursor::new("hello\nworld!");
        assert_eq!(cursor.consume_first_n_while(4, |c| c != '\n'), Some("hell"));
        assert_eq!(cursor.consume_first_n_while(4, |c| c != '\n'), Some("o"));
        assert_eq!(cursor.consume_first_n_while(4, |c| c != '\n'), None);
    }

    #[test]
    fn test_starts_with() {
        let mut cursor = InputCursor::new("hello\nworld!");
        assert!(cursor.starts_with("hell"));
        cursor.skip_n(2);
        assert!(cursor.starts_with("llo\nw"));
        assert!(!cursor.starts_with("?"));

        let mut cursor = InputCursor::new("你好\r\n世界!");
        assert!(cursor.starts_with("你"));
        cursor.skip_n(2);
        assert!(cursor.starts_with("\r\n世"));
        assert!(!cursor.starts_with("?"));
    }

    #[test]
    fn test_skip_to_eol_and_cancel_newline() {
        let mut cursor = InputCursor::new("hello\r\nworld!");
        let start = cursor.pos();
        assert_eq!(start, Position::new(0, 1, 1));
        let end = cursor.skip_to_eol_and_cancel_newline();
        assert_eq!(end, Position::new(5, 1, 6));
        assert_eq!(cursor.substr(start..end), "hello");
        assert_eq!(cursor.remaining(), "world!");
    }
}
