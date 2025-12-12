use crate::utils::*;
use luaoxide::lang::ast::Block;

#[test]
fn hello_world_good() {
    let file = read_lua_file("luafiles/good/hello_world.lua");
    assert!(matches!(luaoxide::parse(&file), Ok(Block { .. })));
}

#[test]
fn hello_world_bad() {
    let file = read_lua_file("luafiles/bad/hello_world.lua");
    assert!(matches!(luaoxide::parse(&file), Err(_)))
}
