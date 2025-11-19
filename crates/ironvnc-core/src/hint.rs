use core::any::Any;

/// Specifies a `str` representation of a name for a PDU.
pub trait Hint: Any + Send + Sync + core::fmt::Debug + 'static {
    /// Returns str representation of a PDU's name.
    fn as_str(&self) -> &'static str;
}

/// A type with a static hint.
pub trait StaticHint {
    /// The hint associated to this type.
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

/// Downcasts the given hint.
pub fn hint_downcast<T: Hint + Any>(hint: &dyn Hint) -> Option<&T> {
    let hint: &dyn Any = hint;
    hint.downcast_ref()
}

/// Checks whether the down-casted hint is of type `T`.
pub fn hint_is<T: Hint + Any>(hint: &dyn Hint) -> bool {
    let hint: &dyn Any = hint;
    hint.is::<T>()
}
