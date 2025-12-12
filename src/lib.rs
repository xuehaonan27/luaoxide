use crate::lang::{HasSpan, LangError};

pub mod lang;
mod registers;
mod types;
mod utils;

pub use crate::lang::parse;

pub fn main() {
    let buf = r#"
    local a = 42
    local b = 24
    for i = 1, 100, 1 do
        b = a - b + i
    end

    print(b)
    "#;

    match parse(buf) {
        Ok(block) => println!("{}", block),
        Err(e) => eprintln!("{:#}", LangError::new(e.span(), e).with_buffer(buf)),
    }
}
