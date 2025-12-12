//! The indexing of tables follows the definition of raw equality in the language.
//! The expressions a[i] and a[j] denote the same table element if and only if i
//! and j are raw equal (that is, equal without metamethods). In particular, floats
//! with integral values are equal to their respective integers (e.g., 1.0 == 1).
//! To avoid ambiguities, any float used as a key that is equal to an integer is
//! converted to that integer. For instance, if you write a[2.0] = true, the actual
//! key inserted into the table will be the integer 2.

use std::ops::{Deref, DerefMut};

use super::ObjectHeader;
use super::traits::LuaTypeTrait;

pub(crate) struct LTable {
    header: ObjectHeader,
    // array_part:
}

impl LuaTypeTrait for LTable {}

struct LTableArrayEntry {}

pub(crate) struct LTablePtr(usize);

impl Deref for LTablePtr {
    type Target = LTable;

    fn deref(&self) -> &Self::Target {
        let x = unsafe { (self.0 as *const Self::Target).as_ref() };
        debug_assert!(
            x.is_some(),
            "Fail to deref LTablePtr located at {:?}",
            (&self) as *const _
        );
        x.unwrap()
    }
}

impl DerefMut for LTablePtr {
    fn deref_mut(&mut self) -> &mut Self::Target {
        let x = unsafe { (self.0 as *const Self::Target as *mut Self::Target).as_mut() };
        debug_assert!(
            x.is_some(),
            "Fail to derefmut LTablePtr located at {:?}",
            (&self) as *const _
        );
        x.unwrap()
    }
}
