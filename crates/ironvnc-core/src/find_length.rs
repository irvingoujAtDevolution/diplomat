use crate::{Error, NeedsContext, StaticName};

pub trait FindLength {
    /// Size of the fixed part of this PDU.
    const FIXED_PART_SIZE: usize;

    /// Try to find the length of this frame given the first bytes.
    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error>;
}

pub trait FindLengthWithCtx: NeedsContext {
    /// Size of the fixed part of this PDU.
    const FIXED_PART_SIZE: usize;

    fn find_frame_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error>;
}

pub trait BodyFindLength {
    const BODY_FIXED_PART_SIZE: usize;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error>;
}

impl<T> FindLength for T
where
    T: BodyFindLength + StaticName,
{
    const FIXED_PART_SIZE: usize = 1 /* message-type */ + <Self as BodyFindLength>::BODY_FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        Ok(Self::find_body_length(&bytes[1..])?.map(|body_length| body_length + 1))
    }
}

pub trait BodyFindLengthWithCtx: NeedsContext {
    const BODY_FIXED_PART_SIZE: usize;

    fn find_body_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error>;
}

impl<T> FindLengthWithCtx for T
where
    T: BodyFindLengthWithCtx + StaticName,
{
    const FIXED_PART_SIZE: usize = 1 /* message-type */ + Self::BODY_FIXED_PART_SIZE;

    fn find_frame_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        Ok(Self::find_body_length_with_ctx(&bytes[1..], ctx)?.map(|body_length| body_length + 1))
    }
}
