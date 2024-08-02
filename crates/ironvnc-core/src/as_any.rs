use alloc::boxed::Box;
use core::any::{Any, TypeId};

/// Type information ([`TypeId`]) may be retrieved at runtime for this type.
///
/// This trait is an extension to [`Any`], whose main purpose
/// is runtime retrieval of shared and mutable references
/// of `Self` as a `&dyn Any` or a `&mut dyn Any` from trait objects.
/// It makes possible downcasting from a trait object into a concrete type.
pub trait AsAny {
    /// Gets the [`TypeId`] of `Self`.
    fn type_id() -> TypeId
    where
        Self: Sized;

    /// Retrieves a `&dyn Any`.
    fn as_any(&self) -> &dyn Any;

    /// Retrieves a `&mut dyn Any`.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Retrieves a [`Box`]`<dyn Any>`.
    ///
    /// [`Box`]: https://doc.rust-lang.org/std/boxed/struct.Box.html
    fn into_any(self: Box<Self>) -> Box<dyn Any>;
}

impl<T: Any> AsAny for T {
    #[inline]
    fn type_id() -> TypeId
    where
        Self: Sized,
    {
        TypeId::of::<T>()
    }

    #[inline]
    fn as_any(&self) -> &dyn Any {
        self
    }

    #[inline]
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    #[inline]
    fn into_any(self: Box<Self>) -> Box<dyn Any> {
        self
    }
}
