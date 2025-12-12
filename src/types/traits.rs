//! Utility traits

/// Any valid Lua type should implement this trait.
pub(crate) trait LuaTypeTrait {}

/// Any callable Lua type should implement this trait.
pub(crate) trait LuaCallbale {
    type ReturnType: LuaTypeTrait;

    fn call(&self) -> Self::ReturnType;
}

/// False and nil should override this trait.
pub(crate) trait LuaLogicBoolean: LuaTypeTrait {
    fn logic_bool(&self) -> bool {
        true
    }
}
