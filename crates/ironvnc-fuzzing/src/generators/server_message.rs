use core::fmt;

use ironvnc_core::{Error, FindLengthWithCtx, PduDecodeWithContext, PduEncode, WriteCursor};
use ironvnc_rfc6143_pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};

use crate::encodings::FuzzEncodingSet;

pub struct ServerMessage<'a>(pub MandatoryServerMessageContext<'a>, pub MandatoryServerMessage<'a>);

impl fmt::Debug for ServerMessage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FuzzServerMessage")
            .field("pixel_format", &self.0.pixel_format)
            .field("message", &self.1)
            .finish()
    }
}

impl<'a> arbitrary::Arbitrary<'a> for ServerMessage<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use ironvnc_core::ArbitraryWithContext as _;

        let pixel_format = u.arbitrary()?;

        let ctx = MandatoryServerMessageContext {
            pixel_format,
            encoding_set: &FuzzEncodingSet,
        };

        let mandatory_server_message = MandatoryServerMessage::arbitrary_with_context(u, &ctx)?;

        Ok(Self(ctx, mandatory_server_message))
    }
}

impl<'a> ServerMessage<'a> {
    pub fn frame_length(&self) -> usize {
        self.1.frame_length()
    }

    pub fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.1.encode_cursor(dst)
    }

    pub fn find_frame_length(bytes: &[u8], ctx: &MandatoryServerMessageContext) -> Result<Option<usize>, Error> {
        MandatoryServerMessage::find_frame_length_with_ctx(bytes, ctx)
    }

    pub fn decode_with_context(
        bytes: &'a [u8],
        ctx: &MandatoryServerMessageContext,
    ) -> Result<MandatoryServerMessage<'a>, Error> {
        MandatoryServerMessage::decode_with_context(bytes, ctx)
    }
}
