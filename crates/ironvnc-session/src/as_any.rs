use alloc::boxed::Box;
use core::any::{Any, TypeId};

// `AsAny` is a pub-in-priv item purposefuly (the blanket implementation should be enough)

/// Type information ([`TypeId`]) may be retrieved at runtime for this type.
pub trait AsAny {
    fn type_id() -> TypeId
    where
        Self: Sized;

    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;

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
