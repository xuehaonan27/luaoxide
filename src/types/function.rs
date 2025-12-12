use crate::types::ObjectHeader;

/// Lua function prototype.
pub(crate) struct LFunctionProto {
    header: ObjectHeader,
    num_params: u8,
    need_registers: u8, // TODO: this field should be register occupied flags

                        // ...
}
