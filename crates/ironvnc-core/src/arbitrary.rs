use arbitrary::Unstructured;

pub trait ArbitraryWithContext<'a>: Sized {
    type Context<'ctx>;

    fn arbitrary_with_context<'ctx>(u: &mut Unstructured<'a>, ctx: Self::Context<'ctx>) -> arbitrary::Result<Self>;
}
