use ironvnc_core::{
    ensure_body_fixed_part_size, impl_pdu_pod, BodyFindLength, ClientPdu, Encoding, EncodingId, Error, Hint,
    PixelFormat, ReadCursor, StaticHint, TypeTag, TypedPduDecode, TypedPduEncode, WriteCursor,
};

/// A client which requests the [ContinuousUpdates] pseudo-encoding is declaring that it wishes to use
/// the [EnableContinuousUpdates] extension. The server must send a [EndOfContinuousUpdates] message
/// the first time it sees a `SetEncodings` message with the _ContinuousUpdates_ pseudo-encoding,
/// in order to inform the client that the extension is supported.
///
/// [ContinuousUpdates]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id112
/// [EnableContinuousUpdates]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#enablecontinuousupdates
/// [EndOfContinuousUpdates]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#endofcontinuousupdates
pub struct ContinuousUpdates;

impl Encoding for ContinuousUpdates {
    const ID: EncodingId = EncodingId::CONTINUOUS_UPDATES;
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

#[derive(Debug, Copy, Clone)]
pub enum ContinuousUpdatesHint {
    EnableContinuousUpdates,
    EndOfContinuousUpdates,
}

impl Hint for ContinuousUpdatesHint {
    fn as_str(&self) -> &'static str {
        match self {
            ContinuousUpdatesHint::EnableContinuousUpdates => "EnableContinuousUpdates",
            ContinuousUpdatesHint::EndOfContinuousUpdates => "EndOfContinuousUpdates",
        }
    }
}

/// [EnableContinuousUpdates] informs the server to switch between only sending [FramebufferUpdate] messages
/// as a result of a [FramebufferUpdateRequest] message, or sending `FramebufferUpdate` messages continuously.
///
/// The client must establish that the server supports this message before sending it.
/// The client can do so using either the [Tight Security Type] authentication, or using the [ContinuousUpdates Pseudo-encoding].
///
/// If _enable-flag_ is non-zero, then the server can start sending `FramebufferUpdate` messages as needed
/// for the area specified by x-position, y-position, width, and height. If continuous updates are already active,
/// then they must remain active and the coordinates must be replaced with the last message seen.
///
/// If _enable-flag_ is zero, then the server must only send `FramebufferUpdate` messages as a result of receiving
/// FramebufferUpdateRequest messages. The server must also immediately send out a [EndOfContinuousUpdates] message.
/// This message must be sent out even if continuous updates were already disabled.
///
/// The server must ignore all incremental update requests (`FramebufferUpdateRequest` with incremental set to non-zero)
/// as long as continuous updates are active. Non-incremental update requests must however be honored, even if the area
/// in such a request does not overlap the area specified for continuous updates.
///
/// [EnableContinuousUpdates]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#747enablecontinuousupdates
/// [FramebufferUpdate]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#framebufferupdate
/// [FramebufferUpdateRequest]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#framebufferupdaterequest
/// [Tight Security Type]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-security-type
/// [ContinuousUpdates Pseudo-encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#continuousupdates-pseudo-encoding
/// [EndOfContinuousUpdates]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#endofcontinuousupdates
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct EnableContinuousUpdates {
    pub enable_flag: bool,
    pub x_position: u16,
    pub y_position: u16,
    pub width: u16,
    pub height: u16,
}

impl ClientPdu for EnableContinuousUpdates {}

impl_pdu_pod!(EnableContinuousUpdates);

impl StaticHint for EnableContinuousUpdates {
    const HINT: &'static dyn Hint = &ContinuousUpdatesHint::EnableContinuousUpdates;
}

impl TypeTag for EnableContinuousUpdates {
    const MESSAGE_TYPE: u8 = 150;
}

impl BodyFindLength for EnableContinuousUpdates {
    const BODY_FIXED_PART_SIZE: usize = 1 /* enable-flag */ + 2 /* x-position */ + 2 /* y-position */
                            + 2 /* width */ + 2 /* height */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> TypedPduDecode<'de> for EnableContinuousUpdates {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Ok(Self {
            enable_flag: src.read_u8() != 0,
            x_position: src.read_u16(),
            y_position: src.read_u16(),
            width: src.read_u16(),
            height: src.read_u16(),
        })
    }
}

impl TypedPduEncode for EnableContinuousUpdates {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        dst.write_u8(u8::from(self.enable_flag));
        dst.write_u16(self.x_position);
        dst.write_u16(self.y_position);
        dst.write_u16(self.width);
        dst.write_u16(self.height);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

/// [EndOfContinuousUpdates] is sent whenever the server sees an [EnableContinuousUpdates] message with enable set to a non-zero value.
/// It indicates that the server has stopped sending continuous updates and is now only reacting to [FramebufferUpdateRequest] messages.
///
/// [EndOfContinuousUpdates]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#755endofcontinuousupdates
/// [EnableContinuousUpdates]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#enablecontinuousupdates
/// [FramebufferUpdateRequest]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#framebufferupdaterequest
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct EndOfContinuousUpdates;

impl_pdu_pod!(EndOfContinuousUpdates);

impl StaticHint for EndOfContinuousUpdates {
    const HINT: &'static dyn Hint = &ContinuousUpdatesHint::EndOfContinuousUpdates;
}

impl TypeTag for EndOfContinuousUpdates {
    const MESSAGE_TYPE: u8 = 150;
}

impl BodyFindLength for EndOfContinuousUpdates {
    const BODY_FIXED_PART_SIZE: usize = 0;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> TypedPduDecode<'de> for EndOfContinuousUpdates {
    fn decode_body_cursor(_: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(EndOfContinuousUpdates)
    }
}

impl TypedPduEncode for EndOfContinuousUpdates {
    fn encode_body_cursor(&self, _: &mut WriteCursor<'_>) -> Result<(), Error> {
        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}
