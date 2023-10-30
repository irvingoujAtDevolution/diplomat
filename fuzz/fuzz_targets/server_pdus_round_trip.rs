#![no_main]

use ironard_pdu::ArdEncoding;
use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::encoding::{EncodingId, EncodingType, Rfc6143Encoding};
use ironvnc_pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc_pdu::{Error, PduDecodeWithContext, PduEncode, PduWithContext};
use libfuzzer_sys::fuzz_target;
use std::fmt::Debug;

#[derive(Debug, PartialEq, arbitrary::Arbitrary)]
enum FuzzMandatoryServerMessage<'a> {
    Rfc6143(MandatoryServerMessageWithContext<'a, Rfc6143Encoding>),
    Ard(MandatoryServerMessageWithContext<'a, ArdEncoding>),
}

#[derive(Debug, PartialEq, Clone)]
pub struct MandatoryServerMessageWithContext<'a, E: EncodingType>(
    MandatoryServerMessageContext,
    MandatoryServerMessage<'a, E>,
);

impl<'a, E> arbitrary::Arbitrary<'a> for MandatoryServerMessageWithContext<'a, E>
where
    E: EncodingType + arbitrary::Arbitrary<'a> + TryFrom<EncodingId, Error = Error>,
{
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        use ironvnc_pdu::ArbitraryWithContext as _;

        let context = MandatoryServerMessageContext::arbitrary(u)?;
        let mandatory_server_message = MandatoryServerMessage::arbitrary_with_context(u, &context)?;

        Ok(Self(context, mandatory_server_message))
    }
}

impl<'a, E> MandatoryServerMessageWithContext<'a, E>
where
    E: EncodingType + TryFrom<EncodingId, Error = Error>,
{
    fn frame_length(&self) -> usize {
        self.1.frame_length()
    }

    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.1.encode_cursor(dst)
    }

    fn find_frame_length(bytes: &[u8], context: &MandatoryServerMessageContext) -> Result<usize, Error> {
        <MandatoryServerMessage<E> as PduWithContext>::find_frame_length(bytes, context)
    }

    fn decode_with_context(
        bytes: &'a [u8],
        context: &MandatoryServerMessageContext,
    ) -> Result<MandatoryServerMessage<'a, E>, Error> {
        MandatoryServerMessage::decode_with_context(bytes, context)
    }
}

fn server_message_round_trip<E>(message: MandatoryServerMessageWithContext<'_, E>)
where
    E: EncodingType + PartialEq + Debug + TryFrom<EncodingId, Error = Error>,
{
    let context = &message.0;

    let expected_frame_length = message.frame_length();

    assert!(is_valid_message(&message.1, context));

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);
    if message.encode_cursor(&mut cursor).is_ok() {
        assert_eq!(cursor.pos(), expected_frame_length);

        // The message is expected to be valid, check for additional properties

        let expected_length =
            MandatoryServerMessageWithContext::<E>::find_frame_length(&buf, context).expect("frame length");
        assert_eq!(buf.len(), expected_length);

        let round_tripped_message =
            MandatoryServerMessageWithContext::decode_with_context(&buf, context).expect("message");
        assert_eq!(message.1, round_tripped_message);
    }
}

fn is_valid_message<E>(message: &MandatoryServerMessage<'_, E>, context: &MandatoryServerMessageContext) -> bool
where
    E: EncodingType,
{
    if let MandatoryServerMessage::FramebufferUpdate(framebuffer_update) = message {
        framebuffer_update
            .rectangles
            .iter()
            .all(|rect| rect.data_length_is_valid(&context.pixel_format))
    } else {
        true
    }
}

fuzz_target!(|message: FuzzMandatoryServerMessage| {
    match message {
        FuzzMandatoryServerMessage::Rfc6143(rfc6143_message) => server_message_round_trip(rfc6143_message),
        FuzzMandatoryServerMessage::Ard(ard_message) => server_message_round_trip(ard_message),
    }
});
