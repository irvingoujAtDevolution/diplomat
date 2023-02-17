use bytes::{Bytes, BytesMut};
use ironvnc_proto::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_proto::Message;
use proptest::prelude::*;

fn assert_encode_decode_round_trip_property<M>(message: M)
where
    M: core::fmt::Debug + Message + PartialEq,
{
    let mut dst = BytesMut::new();
    message.encode(&mut dst).expect("message payload");
    let mut src = dst.freeze();

    let expected_length = M::find_frame_length(&src).expect("frame length");
    assert_eq!(src.len(), expected_length);

    let round_tripped_message = M::decode(&mut src).expect("message");

    assert_eq!(message, round_tripped_message);
}

macro_rules! encode_decode_round_trip_tests {
    ($( $generator_name:ident; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironvnc_proto_generators::$generator_name())| {
                    assert_encode_decode_round_trip_property(message);
                })
            }
        )+
    };
}

encode_decode_round_trip_tests! {
    protocol_version;
    security_list_v37;
    security_choice_v37;
    security_choice_v33;
    security_result_v38;
    security_result_v33;
}

fn assert_decode_encode_round_trip_property<M>(original_payload: Bytes)
where
    M: core::fmt::Debug + Message + PartialEq,
{
    let mut src = original_payload.clone();
    let decoded = M::decode(&mut src).expect("message");

    let mut dst = BytesMut::new();
    decoded.encode(&mut dst).expect("message payload");
    let round_tripped_payload = dst.freeze();

    assert_eq!(original_payload, round_tripped_payload);
}

#[test]
fn any_payload() {
    proptest!(|((message_name, payload) in ironvnc_proto_generators::any_payload())| {
        match message_name {
            "ProtocolVersion" => assert_decode_encode_round_trip_property::<ProtocolVersion>(payload),
            "SecurityListV37" => assert_decode_encode_round_trip_property::<SecurityListV37>(payload),
            "SecurityChoiceV37" => assert_decode_encode_round_trip_property::<SecurityChoiceV37>(payload),
            "SecurityChoiceV33" => assert_decode_encode_round_trip_property::<SecurityChoiceV33>(payload),
            "SecurityResultV38" => assert_decode_encode_round_trip_property::<SecurityResultV38>(payload),
            "SecurityResultV33" => assert_decode_encode_round_trip_property::<SecurityResultV33>(payload),
            _ => panic!("Missing case"),
        }
    })
}
