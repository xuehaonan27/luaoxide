//! Lua boolean type.

use super::traits::{LuaLogicBoolean, LuaTypeTrait};

#[repr(u8)]
pub(crate) enum LBoolean {
    True,
    False,
}

impl LuaTypeTrait for LBoolean {}

impl LuaLogicBoolean for LBoolean {
    fn logic_bool(&self) -> bool {
        match self {
            LBoolean::False => false,
            LBoolean::True => true,
        }
    }
}
