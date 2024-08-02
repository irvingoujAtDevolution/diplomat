use arbitrary::Unstructured;

/// Defines a way to generate arbitrary values with context.
pub trait ArbitraryWithContext<'a>: Sized {
    /// Context.
    type Context<'ctx>;

    /// Generates an arbitrary value of the implementing type with a given context.
    fn arbitrary_with_context<'ctx>(u: &mut Unstructured<'a>, ctx: Self::Context<'ctx>) -> arbitrary::Result<Self>;
}
