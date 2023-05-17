#![no_main]

use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc_pdu::{Error, PduDecodeWithContext, PduEncode, PduWithContext};
use libfuzzer_sys::fuzz_target;

#[derive(Debug, PartialEq, Clone)]
pub struct MandatoryServerMessageWithContext<'a>(MandatoryServerMessageContext, MandatoryServerMessage<'a>);

impl<'a> arbitrary::Arbitrary<'a> for MandatoryServerMessageWithContext<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let context = MandatoryServerMessageContext::arbitrary(u)?;
        let mandatory_server_message = MandatoryServerMessage::arbitrary_with_context(&context, u)?;

        Ok(Self(context, mandatory_server_message))
    }
}

impl<'a> MandatoryServerMessageWithContext<'a> {
    fn frame_length(&self) -> usize {
        self.1.frame_length()
    }

    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.1.encode_cursor(dst)
    }

    fn find_frame_length(context: &MandatoryServerMessageContext, bytes: &[u8]) -> Result<usize, Error> {
        <MandatoryServerMessage as PduWithContext>::find_frame_length(context, bytes)
    }

    fn decode_with_context(
        context: &MandatoryServerMessageContext,
        bytes: &'a [u8],
    ) -> Result<MandatoryServerMessage<'a>, Error> {
        MandatoryServerMessage::decode_with_context(context, bytes)
    }
}

fuzz_target!(|message: MandatoryServerMessageWithContext<'_>| {
    let expected_frame_length = message.frame_length();

    let context = message.0.clone();

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);

    if message.encode_cursor(&mut cursor).is_ok() {
        assert_eq!(cursor.pos(), expected_frame_length);

        let expected_length =
            MandatoryServerMessageWithContext::find_frame_length(&context, &buf).expect("frame length");
        assert_eq!(buf.len(), expected_length);
        let round_tripped_message =
            MandatoryServerMessageWithContext::decode_with_context(&context, &buf).expect("message");

        assert_eq!(message.1, round_tripped_message);
    }
});
