use core::fmt;

use ironvnc_core::{DecodeWithContext as _, Encode as _, Error, FindLengthWithCtx as _, WriteCursor};
use ironvnc_rfc6143_pdu::server::{FramebufferUpdate, FramebufferUpdateContext};

use crate::encodings::FuzzEncodingSet;

pub struct FramebufferUpdateMessage<'a>(pub FramebufferUpdateContext<'a>, pub FramebufferUpdate<'a>);

impl fmt::Debug for FramebufferUpdateMessage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FuzzServerMessage")
            .field("pixel_format", &self.0.pixel_format)
            .field("message", &self.1)
            .finish()
    }
}

impl<'a> arbitrary::Arbitrary<'a> for FramebufferUpdateMessage<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use ironvnc_core::ArbitraryWithContext as _;

        let pixel_format = u.arbitrary()?;

        let ctx = FramebufferUpdateContext {
            pixel_format,
            encoding_set: &FuzzEncodingSet,
        };

        let mandatory_server_message = FramebufferUpdate::arbitrary_with_context(u, &ctx)?;

        Ok(Self(ctx, mandatory_server_message))
    }
}

impl<'a> FramebufferUpdateMessage<'a> {
    pub fn frame_length(&self) -> usize {
        self.1.frame_length()
    }

    pub fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.1.encode_cursor(dst)
    }

    pub fn find_frame_length(bytes: &[u8], ctx: &FramebufferUpdateContext<'_>) -> Result<Option<usize>, Error> {
        FramebufferUpdate::find_frame_length_with_ctx(bytes, ctx)
    }

    pub fn decode_with_context(
        bytes: &'a [u8],
        ctx: &FramebufferUpdateContext<'_>,
    ) -> Result<FramebufferUpdate<'a>, Error> {
        FramebufferUpdate::decode_with_context(bytes, ctx)
    }
}
