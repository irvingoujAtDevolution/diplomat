use alloc::boxed::Box;
#[cfg(not(feature = "std"))]
use alloc::collections::BTreeMap as Map;
#[cfg(not(feature = "std"))]
use alloc::collections::btree_map::IntoIter as IntoIterImpl;
use core::any::TypeId;
use core::fmt;
use core::fmt::{Debug, Formatter};
#[cfg(feature = "std")]
use std::collections::HashMap as Map;
#[cfg(feature = "std")]
use std::collections::hash_map::IntoIter as IntoIterImpl;

use ironvnc_core::AsAny;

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

impl Debug for Extension {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "Extension")
    }
}

impl PartialEq for Extension {
    fn eq(&self, _: &Self) -> bool {
        panic!(
            "We shouldn't compare two Extension.\
            PartialEq is only implemented this way to be able compare two SessionEvent \
             which are known to not contain Extension (e.g in unit tests). \
             This is not supposed to be used in production"
        )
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
        let type_id = T::type_id();
        self.map
            .insert(type_id, Extension::new(val))
            .and_then(|ext| ext.downcast())
    }

    /// Gets a reference to a type previously inserted.
    pub fn get<T: AsAny + Send + Sync + 'static>(&self) -> Option<&T> {
        let type_id = T::type_id();
        self.map
            .get(&type_id)
            .map(|ext| ext.downcast_ref().expect("a value of type T"))
    }

    /// Gets a mutable reference to type previously inserted.
    pub fn get_mut<T: AsAny + Send + Sync + 'static>(&mut self) -> Option<&mut T> {
        let type_id = T::type_id();
        self.map
            .get_mut(&type_id)
            .map(|ext| ext.downcast_mut().expect("a value of type T"))
    }

    /// Removes a type from this [`Extensions`].
    ///
    /// If a value was inserted for this type, it will be returned.
    pub fn remove<T: AsAny + Send + Sync + 'static>(&mut self) -> Option<T> {
        let type_id = T::type_id();
        self.map.remove(&type_id).and_then(|ext| ext.downcast())
    }
}

impl Extend<(TypeId, Extension)> for Extensions {
    fn extend<T: IntoIterator<Item = (TypeId, Extension)>>(&mut self, iter: T) {
        self.map.extend(iter)
    }
}

impl IntoIterator for Extensions {
    type Item = (TypeId, Extension);
    type IntoIter = IntoIterImpl<TypeId, Extension>;

    fn into_iter(self) -> Self::IntoIter {
        self.map.into_iter()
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
