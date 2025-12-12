#[repr(transparent)]
pub(crate) struct LInteger(usize);

impl From<usize> for LInteger {
    fn from(value: usize) -> Self {
        Self(value)
    }
}
