use bitflags::bitflags;
use ironvnc_core::{
    BodyFindLength, ClientPdu, DecodeBody, EncodeBody, Encoding, EncodingId, Error, Hint, IntoOwned, Padding,
    PixelFormat, ReadCursor, StaticHint, TypeTag, VncSlice, WriteCursor, cast_length, check_body_fixed_part_size,
    ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

#[derive(Debug, Copy, Clone)]
pub struct FenceHint;

impl Hint for FenceHint {
    fn as_str(&self) -> &'static str {
        "Fence"
    }
}

bitflags! {
    /// The [flags] informs the peer if this is a new request, or a response to a peer request sent earlier,
    /// as well as what kind of synchronisation that is desired. The peer should not delay the response
    /// more than necessary, even if the synchronisation requirements would allow it.
    ///```
    /// Bit  	Description
    /// 0    	BlockBefore
    /// 1     BlockAfter
    /// 2    	SyncNext
    /// 3-30 	Currently unused
    /// 31   	Request
    ///```
    /// *BlockBefore*
    ///
    ///     All messages preceding this one must have finished processing and taken effect before the response is sent.
    ///     Messages following this one are unaffected and may be processed in any order the protocol permits, even before the response is sent.
    ///
    /// *BlockAfter*
    ///
    ///     All messages following this one must not start processing until the response is sent.
    ///     Messages preceding this one are unaffected and may be processed in any order the protocol permits,
    ///     even being delayed until after the response is sent.
    /// *SyncNext*
    ///
    ///     The message following this one must be executed in an atomic manner so that anything preceding the fence response
    ///     must not be affected by the message, and anything following the fence response must be affected by the message.
    ///     Anything unaffected by the following message can be sent at any time the protocol permits.
    /// *Request*
    ///
    ///     Indicates that this is a new request and that a response is expected.
    ///     If this bit is cleared then this message is a response to an earlier request.
    ///
    /// [flags]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#748clientfence
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct FenceFlags: u32 {
        const BLOCK_BEFORE = 1 << 0;
        const BLOCK_AFTER = 1 << 1;
        const SYNC_NEXT = 1 << 2;
        const REQUEST = 1 << 31;

        const _ = !0;
    }
}

/// Peer supporting the [Fence] extension sends this to request a synchronisation of the data stream.
/// The flags byte informs the peer if this is a new request, or a response to a peer request sent earlier,
/// as well as what kind of synchronisation that is desired. The peer should not delay the response
/// more than necessary, even if the synchronisation requirements would allow it.
///
/// [Fence]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#748clientfence
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Fence<'a> {
    pub flags: FenceFlags,
    pub payload: VncSlice<'a>,
}

impl ClientPdu for Fence<'_> {}

impl_pdu_borrowing!(Fence, OwnedFence);

impl IntoOwned for Fence<'_> {
    type Owned = OwnedFence;

    fn into_owned(self) -> Self::Owned {
        OwnedFence {
            flags: self.flags,
            payload: self.payload.into_owned(),
        }
    }
}

impl StaticHint for Fence<'_> {
    const HINT: &'static dyn Hint = &FenceHint;
}

impl TypeTag for Fence<'_> {
    const MESSAGE_TYPE: u8 = 248;
}

impl BodyFindLength for Fence<'_> {
    const BODY_FIXED_PART_SIZE: usize = 3 /* padding */ + 4 /* flags */ + 1 /* length */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);
        let mut src = ReadCursor::new(bytes);

        Padding::<3>::read(&mut src);
        let _flags = src.read_u32();
        let length = usize::from(src.read_u8());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "can't overflow since length can't be more than u8::MAX"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + length))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for Fence<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<3>::read(src);

        let flags = FenceFlags::from_bits_retain(src.read_u32());
        let length = usize::from(src.read_u8());

        ensure_size!(in: src, size: length);

        Ok(Self {
            flags,
            payload: src.read_slice(length).into(),
        })
    }
}

impl EncodeBody for Fence<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<3>::write(dst);
        dst.write_u32(self.flags.bits());
        dst.write_u8(cast_length!(self.payload.len(), "payload length")?);
        dst.write_slice(&self.payload);

        Ok(())
    }

    fn body_length(&self) -> usize {
        let out = Self::BODY_FIXED_PART_SIZE.saturating_add(self.payload.len());
        debug_assert_ne!(out, usize::MAX);
        out
    }
}

impl Encoding for Fence<'_> {
    const ID: EncodingId = EncodingId::FENCE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;
    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }
    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Ok(Some(0))
    }
}
