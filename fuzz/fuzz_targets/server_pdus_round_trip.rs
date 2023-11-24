#![no_main]

use core::fmt;
use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::encoding::data_length_is_valid_for_rectangle;
use ironvnc_pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc_pdu::{Error, PduDecodeWithContext, PduEncode, PduWithContext};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|message: FuzzServerMessage| {
    oracle(message);
});

fn oracle(message: FuzzServerMessage<'_>) {
    let context = &message.0;

    let expected_frame_length = message.frame_length();

    // Sanity check, if this fails, there is likely a bug in an implementation of the Arbitrary trait.
    assert!(is_valid_message(&message));

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);
    if message.encode_cursor(&mut cursor).is_ok() {
        assert_eq!(cursor.pos(), expected_frame_length);

        // The message is expected to be valid, check for additional properties

        let expected_length = FuzzServerMessage::find_frame_length(&buf, context).expect("frame length");
        assert_eq!(buf.len(), expected_length);

        let round_tripped_message = FuzzServerMessage::decode_with_context(&buf, context).expect("message");
        assert_eq!(message.1, round_tripped_message);
    }
}

pub struct FuzzServerMessage<'a>(MandatoryServerMessageContext<'a>, MandatoryServerMessage<'a>);

impl fmt::Debug for FuzzServerMessage<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FuzzServerMessage")
            .field("pixel_format", &self.0.pixel_format)
            .field("message", &self.1)
            .finish()
    }
}

impl<'a> arbitrary::Arbitrary<'a> for FuzzServerMessage<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use ironvnc_pdu::ArbitraryWithContext as _;

        let pixel_format = u.arbitrary()?;

        let ctx = MandatoryServerMessageContext {
            pixel_format,
            encoding_set: &FuzzEncodingSet,
        };

        let mandatory_server_message = MandatoryServerMessage::arbitrary_with_context(u, &ctx)?;

        Ok(Self(ctx, mandatory_server_message))
    }
}

impl<'a> FuzzServerMessage<'a> {
    fn frame_length(&self) -> usize {
        self.1.frame_length()
    }

    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.1.encode_cursor(dst)
    }

    fn find_frame_length(bytes: &[u8], context: &MandatoryServerMessageContext) -> Result<usize, Error> {
        <MandatoryServerMessage as PduWithContext>::find_frame_length(bytes, context)
    }

    fn decode_with_context(
        bytes: &'a [u8],
        context: &MandatoryServerMessageContext,
    ) -> Result<MandatoryServerMessage<'a>, Error> {
        MandatoryServerMessage::decode_with_context(bytes, context)
    }
}

fn is_valid_message(message: &FuzzServerMessage) -> bool {
    if let MandatoryServerMessage::FramebufferUpdate(framebuffer_update) = &message.1 {
        framebuffer_update
            .rectangles
            .iter()
            .all(|rect| data_length_is_valid_for_rectangle(message.0.encoding_set, rect, &message.0.pixel_format))
    } else {
        true
    }
}

use encodings::FuzzEncodingSet;

mod encodings {
    use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfoId, ArdDisplayInfoId2, ArdMvs};
    use ironvnc_pdu::define_encoding_set;
    use ironvnc_pdu::encoding::{Cursor, Raw, Zlib};
    use ironvnc_pdu::screen::ExtendedDesktopSize;

    define_encoding_set! {
        /// The set of all encodings supported by IronVNC
        pub struct FuzzEncodingSet => enum FuzzEncoding {
            Raw,
            Zlib,
            Cursor,
            ExtendedDesktopSize,
            ArdMvs,
            ArdDisplayInfoId,
            ArdDisplayInfoId2,
            ArdCursorImageAlpha,
            ArdCursorPosition,
        }
    }
}
