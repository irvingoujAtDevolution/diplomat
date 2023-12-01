use alloc::boxed::Box;
#[cfg(not(feature = "std"))]
use alloc::collections::BTreeMap as Map;
use core::any::TypeId;
use core::fmt;
#[cfg(feature = "std")]
use std::collections::HashMap as Map;

use crate::as_any::AsAny;

/// Erased type for downcastable user-defined type.
pub struct Extension {
    inner: Box<dyn AsAny + Send + Sync>,
}

impl Extension {
    #[inline]
    pub fn new<T: AsAny + Send + Sync + 'static>(val: T) -> Self {
        Self { inner: Box::new(val) }
    }

    #[inline]
    pub fn type_id(&self) -> TypeId {
        self.inner.as_ref().as_any().type_id()
    }

    #[inline]
    pub fn downcast_ref<T: AsAny + Send + Sync + 'static>(&self) -> Option<&T> {
        self.inner.as_ref().as_any().downcast_ref()
    }

    #[inline]
    pub fn downcast_mut<T: AsAny + Send + Sync + 'static>(&mut self) -> Option<&mut T> {
        self.inner.as_mut().as_any_mut().downcast_mut()
    }

    #[inline]
    pub fn downcast<T: AsAny + Send + Sync + 'static>(self) -> Option<T> {
        self.inner.into_any().downcast().ok().map(|boxed| *boxed)
    }
}

/// A type map of VNC session extensions.
///
/// This is intended to be used by session handlers to extend the protocol with user-defined data.
pub struct Extensions {
    map: Map<TypeId, Extension>,
}

impl Extensions {
    #[inline]
    pub fn new() -> Self {
        Self { map: Map::new() }
    }

    /// Inserts a type into this [`Extensions`].
    pub fn insert<T: AsAny + Send + Sync + 'static>(&mut self, val: T) -> Option<T> {
        let type_id = TypeId::of::<T>();
        self.map
            .insert(type_id, Extension::new(val))
            .and_then(|ext| ext.downcast())
    }

    /// Gets a reference to a type previously inserted.
    pub fn get<T: AsAny + Send + Sync + 'static>(&self) -> Option<&T> {
        let type_id = TypeId::of::<T>();
        self.map
            .get(&type_id)
            .map(|ext| ext.downcast_ref().expect("a value of type T"))
    }

    /// Gets a mutable reference to type previously inserted.
    pub fn get_mut<T: AsAny + Send + Sync + 'static>(&mut self) -> Option<&mut T> {
        let type_id = TypeId::of::<T>();
        self.map
            .get_mut(&type_id)
            .map(|ext| ext.downcast_mut().expect("a value of type T"))
    }

    /// Removes a type from this [`Extensions`].
    ///
    /// If a value was inserted for this type, it will be returned.
    pub fn remove<T: AsAny + Send + Sync + 'static>(&mut self) -> Option<T> {
        let type_id = TypeId::of::<T>();
        self.map.remove(&type_id).and_then(|ext| ext.downcast())
    }
}

impl Default for Extensions {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Extensions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Extensions")
            .field("n_extensions", &self.map.len())
            .finish_non_exhaustive()
    }
}
