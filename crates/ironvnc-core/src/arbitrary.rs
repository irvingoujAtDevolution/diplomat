use arbitrary::Unstructured;

/// Defines a way to generate arbitrary values with context.
pub trait ArbitraryWithContext<'a>: Sized {
    /// Context.
    type Context<'ctx>;

    /// Generates an arbitrary value of the implementing type with a given context.
    ///
    /// # Errors
    ///
    /// An error is propagated in case [`arbitrary::Arbitrary`] failed.
    fn arbitrary_with_context(u: &mut Unstructured<'a>, ctx: Self::Context<'_>) -> arbitrary::Result<Self>;
}
