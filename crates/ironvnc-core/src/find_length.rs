use crate::{Error, NeedsContext, StaticName};

/// Finds the precise byte count required to decode the frame from a possibly partial input.
/// Incorrectly reading too few or too many bytes will lead to program malfunctions and
/// generally ends the session.
pub trait FindLength {
    /// Size of the fixed part of frame.
    const FIXED_PART_SIZE: usize;

    /// Try to find the length of this frame given the first bytes.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to find the frame length
    /// (e.g., the message is not valid).
    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error>;
}

/// Finds the precise byte count with context required to decode the frame from a possibly partial input.
/// Incorrectly reading too few or too many bytes will lead to program malfunctions and
/// generally ends the session.
pub trait FindLengthWithCtx: NeedsContext {
    /// Size of the fixed part of the frame.
    const FIXED_PART_SIZE: usize;

    /// Try to find the length of the frame given the first bytes and context.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to find the frame length
    /// (e.g., the message is not valid).
    fn find_frame_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error>;
}
/// Finds the precise byte count required to decode the frame's body from a possibly partial input.
/// Incorrectly reading too few or too many bytes will lead to program malfunctions and
/// generally ends the session.
pub trait BodyFindLength {
    /// Size of the fixed part of the frame's body.
    const BODY_FIXED_PART_SIZE: usize;

    /// Try to find the length of the frame's body given the first bytes.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to find the frame length
    /// (e.g., the message is not valid).
    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error>;
}

impl<T> FindLength for T
where
    T: BodyFindLength + StaticName,
{
    const FIXED_PART_SIZE: usize = 1 /* message-type */ + <Self as BodyFindLength>::BODY_FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        let Some(body_length) = Self::find_body_length(&bytes[1..])? else {
            return Ok(None);
        };
        let Some(length) = body_length.checked_add(1) else {
            return Err(Error::FieldTooBig {
                name: T::NAME,
                field: "frame_length",
            });
        };
        Ok(Some(length))
    }
}

/// Finds the precise byte count with context required to decode the frame's body from a possibly partial input.
/// Incorrectly reading too few or too many bytes will lead to program malfunctions and
/// generally ends the session.
pub trait BodyFindLengthWithCtx: NeedsContext {
    /// Size of the fixed part of the frame's body.
    const BODY_FIXED_PART_SIZE: usize;

    /// Try to find the length of the frame's body given the first bytes and context.
    ///
    /// # Errors
    ///
    /// An error can be returned in case it's not possible to find the frame length
    /// (e.g., the message is not valid).
    fn find_body_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error>;
}

impl<T> FindLengthWithCtx for T
where
    T: BodyFindLengthWithCtx + StaticName,
{
    const FIXED_PART_SIZE: usize = 1 /* message-type */ + Self::BODY_FIXED_PART_SIZE;

    fn find_frame_length_with_ctx(bytes: &[u8], ctx: Self::Context<'_>) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        let Some(body_length) = Self::find_body_length_with_ctx(&bytes[1..], ctx)? else {
            return Ok(None);
        };
        let Some(length) = body_length.checked_add(1) else {
            return Err(Error::FieldTooBig {
                name: T::NAME,
                field: "frame_length",
            });
        };
        Ok(Some(length))
    }
}
