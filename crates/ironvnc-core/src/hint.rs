use core::any::Any;

use crate::AsAny;

pub trait Hint: AsAny + Send + Sync + core::fmt::Debug + 'static {
    fn as_str(&self) -> &'static str;
}

/// A type with a static hint.
pub trait StaticHint {
    /// Hint associated to this type.
    const HINT: &'static dyn Hint;
}

/// A type from which a hint can be retrieved dynamically.
pub trait GetHint {
    /// Returns the hint associated to this value.
    fn hint(&self) -> &'static dyn Hint;
}

impl<T: StaticHint> GetHint for T {
    fn hint(&self) -> &'static dyn Hint {
        T::HINT
    }
}

assert_obj_safe!(GetHint);

/// Gets the hint of this value.
pub fn hint<T: GetHint>(value: &T) -> &'static dyn Hint {
    value.hint()
}

pub fn hint_downcast<T: Hint + Any>(hint: &dyn Hint) -> Option<&T> {
    hint.as_any().downcast_ref()
}

pub fn hint_is<T: Hint + Any>(hint: &dyn Hint) -> bool {
    hint.as_any().is::<T>()
}
