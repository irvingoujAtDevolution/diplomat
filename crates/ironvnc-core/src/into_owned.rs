/// Trait used to produce an owned version of the given type.
pub trait IntoOwned: Sized {
    /// Owned representation of a type.
    type Owned: 'static;
    /// Consumes `Self` and returns an owned version of the valuetype.
    fn into_owned(self) -> Self::Owned;
}
