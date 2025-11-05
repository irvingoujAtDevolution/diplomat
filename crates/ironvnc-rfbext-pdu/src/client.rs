use ironvnc_core::{
    BodyFindLength, ClientPdu, Decode as _, DecodeBody, Encode as _, EncodeBody, Error, FindLength as _, Hint,
    IntoOwned, ReadCursor, StaticHint, TypeTag, VncStr, WriteCursor, impl_pdu_borrowing,
};
use ironvnc_rfc6143_pdu::client::ClientCutText as Rfc6143ClientCutText;
use ironvnc_rfc6143_pdu::clipboard::Rfc6143Clipboard;

use crate::clipboard::RfbExtClipboard;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ClientCutTextExtended<'a> {
    pub clipboard: RfbExtClipboard<'a>,
}

impl<'a> ClientCutTextExtended<'a> {
    pub fn new(text: VncStr<'a>) -> Self {
        Self {
            clipboard: RfbExtClipboard::Rfc6143(Rfc6143Clipboard { text }),
        }
    }
}

impl_pdu_borrowing!(ClientCutTextExtended, OwnedClientCutTextExtended);

impl ClientPdu for ClientCutTextExtended<'_> {}

impl TypeTag for ClientCutTextExtended<'_> {
    const MESSAGE_TYPE: u8 = Rfc6143ClientCutText::MESSAGE_TYPE;
}

impl StaticHint for ClientCutTextExtended<'_> {
    const HINT: &'static dyn Hint = Rfc6143ClientCutText::HINT;
}

impl BodyFindLength for ClientCutTextExtended<'_> {
    const BODY_FIXED_PART_SIZE: usize = RfbExtClipboard::FIXED_PART_SIZE;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        RfbExtClipboard::find_frame_length(bytes)
    }
}

impl EncodeBody for ClientCutTextExtended<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.clipboard.encode_cursor(dst)?;

        Ok(())
    }

    fn body_length(&self) -> usize {
        self.clipboard.frame_length()
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for ClientCutTextExtended<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self {
            clipboard: RfbExtClipboard::decode_cursor(src)?,
        })
    }
}

impl IntoOwned for ClientCutTextExtended<'_> {
    type Owned = OwnedClientCutTextExtended;

    fn into_owned(self) -> Self::Owned {
        ClientCutTextExtended {
            clipboard: self.clipboard.into_owned(),
        }
    }
}
