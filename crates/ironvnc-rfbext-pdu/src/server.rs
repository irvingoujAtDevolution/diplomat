use ironvnc_core::{
    BodyFindLength, Decode as _, DecodeBody, Encode as _, EncodeBody, Error, FindLength as _, Hint, IntoOwned,
    ReadCursor, ServerPdu, StaticHint, TypeTag, VncStr, WriteCursor, impl_pdu_borrowing,
};
use ironvnc_rfc6143_pdu::clipboard::Rfc6143Clipboard;
use ironvnc_rfc6143_pdu::server::ServerCutText;

use crate::clipboard::RfbExtClipboard;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ServerCutTextExtended<'a> {
    pub clipboard: RfbExtClipboard<'a>,
}

impl<'a> ServerCutTextExtended<'a> {
    pub fn new(text: VncStr<'a>) -> Self {
        Self {
            clipboard: RfbExtClipboard::Rfc6143(Rfc6143Clipboard { text }),
        }
    }
}

impl_pdu_borrowing!(ServerCutTextExtended, OwnedServerCutTextExtended);

impl IntoOwned for ServerCutTextExtended<'_> {
    type Owned = OwnedServerCutTextExtended;

    fn into_owned(self) -> Self::Owned {
        ServerCutTextExtended {
            clipboard: self.clipboard.into_owned(),
        }
    }
}

impl ServerPdu for ServerCutTextExtended<'_> {}

impl StaticHint for ServerCutTextExtended<'_> {
    const HINT: &'static dyn Hint = ServerCutText::HINT;
}

impl TypeTag for ServerCutTextExtended<'_> {
    const MESSAGE_TYPE: u8 = ServerCutText::MESSAGE_TYPE;
}

impl BodyFindLength for ServerCutTextExtended<'_> {
    const BODY_FIXED_PART_SIZE: usize = RfbExtClipboard::FIXED_PART_SIZE;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        RfbExtClipboard::find_frame_length(bytes)
    }
}

impl EncodeBody for ServerCutTextExtended<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.clipboard.encode_cursor(dst)?;

        Ok(())
    }

    fn body_length(&self) -> usize {
        self.clipboard.frame_length()
    }
}

impl<'de> DecodeBody<'de> for ServerCutTextExtended<'de> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self {
            clipboard: RfbExtClipboard::decode_cursor(src)?,
        })
    }
}
