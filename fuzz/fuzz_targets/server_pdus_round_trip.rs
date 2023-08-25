#![no_main]

use ironard_pdu::EncodingSetArd;
use ironvnc_pdu::cursor::WriteCursor;
use ironvnc_pdu::encoding::{EncodingSet, EncodingSetArbitrary, EncodingSetRfc6143};
use ironvnc_pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc_pdu::{Error, PduDecodeWithContext, PduEncode, PduWithContext};
use libfuzzer_sys::fuzz_target;
use std::fmt::Debug;

#[derive(Debug, PartialEq, arbitrary::Arbitrary)]
struct MandatoryServerMessages<'a> {
    vnc_message: MandatoryServerMessageWithContext<'a, EncodingSetRfc6143>,
    ard_message: MandatoryServerMessageWithContext<'a, EncodingSetArd>,
}

#[derive(Debug, PartialEq, Clone)]
pub struct MandatoryServerMessageWithContext<'a, E: EncodingSet>(
    MandatoryServerMessageContext,
    MandatoryServerMessage<'a, E>,
);

impl<'a, E> arbitrary::Arbitrary<'a> for MandatoryServerMessageWithContext<'a, E>
where
    E: EncodingSet + EncodingSetArbitrary<EncodingSet = E>,
{
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let context = MandatoryServerMessageContext::arbitrary(u)?;
        let mandatory_server_message = MandatoryServerMessage::arbitrary_with_context(&context, u)?;

        Ok(Self(context, mandatory_server_message))
    }
}

impl<'a, E> MandatoryServerMessageWithContext<'a, E>
where
    E: EncodingSet,
{
    fn frame_length(&self) -> usize {
        self.1.frame_length()
    }

    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.1.encode_cursor(dst)
    }

    fn find_frame_length(context: &MandatoryServerMessageContext, bytes: &[u8]) -> Result<usize, Error> {
        <MandatoryServerMessage<E> as PduWithContext>::find_frame_length(context, bytes)
    }

    fn decode_with_context(
        context: &MandatoryServerMessageContext,
        bytes: &'a [u8],
    ) -> Result<MandatoryServerMessage<'a, E>, Error> {
        MandatoryServerMessage::decode_with_context(context, bytes)
    }
}

fn server_message_round_trip<E: EncodingSet + PartialEq + Debug>(message: MandatoryServerMessageWithContext<'_, E>) {
    let expected_frame_length = message.frame_length();

    let context = message.0.clone();

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);

    if message.encode_cursor(&mut cursor).is_ok() {
        assert_eq!(cursor.pos(), expected_frame_length);

        let expected_length =
            MandatoryServerMessageWithContext::<E>::find_frame_length(&context, &buf).expect("frame length");
        assert_eq!(buf.len(), expected_length);
        let round_tripped_message =
            MandatoryServerMessageWithContext::decode_with_context(&context, &buf).expect("message");

        assert_eq!(message.1, round_tripped_message);
    }
}

fuzz_target!(|message: MandatoryServerMessages| {
    let MandatoryServerMessages {
        vnc_message,
        ard_message,
    } = message;

    server_message_round_trip(vnc_message);
    server_message_round_trip(ard_message);
});
