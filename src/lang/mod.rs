//! Lua parser adapted from cc-ru/luaparse-rs
pub mod ast;
mod cursor;
mod error;
mod lex;
mod parser;
mod printer;
mod span;
mod token;
mod visitor;

pub use cursor::InputCursor;
pub use error::LangError;
pub use lex::{LexError, LexErrorInner, Lexer};
pub use parser::{Parser, ParserError};
pub use span::{HasSpan, Position, Span};
pub use visitor::{AstDescend, VisitorMut};

pub fn parse(input: &str) -> Result<ast::Block<'_>, ParserError<'_>> {
    Parser::new(Lexer::new(InputCursor::new(input))).chunk()
}
