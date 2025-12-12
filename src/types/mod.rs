mod boolean;
mod function;
mod integer;
mod table;
mod traits;

use atomic::Atomic;

/// Markword ... It's as wide as the platform pointer.
struct MarkWord(usize);

struct ObjectHeader {
    mark: Atomic<MarkWord>,
}

#[repr(usize)]
pub(crate) enum LValue {
    LValueBoolean(boolean::LBoolean),
    LValueInteger(integer::LInteger),
    LValueTablePtr(table::LTablePtr),
}
