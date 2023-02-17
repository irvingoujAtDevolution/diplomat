use bytes::{Bytes, BytesMut};
use ironvnc_proto::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_proto::Message;
use ironvnc_proto_generators::any_payload;
use proptest::prelude::*;

fn assert_consumed_equal_frame_length_property<M>(mut src: Bytes)
where
    M: core::fmt::Debug + Message + PartialEq,
{
    let frame_length = M::find_frame_length(&src).expect("required length");
    assert!(src.len() >= frame_length);

    let src_len_before = src.len();
    let _ = M::decode(&mut src).expect("message");
    let src_len_after = src.len();

    // Make sure we consumed as much bytes as expected
    assert_eq!(src_len_before - src_len_after, frame_length);
}

#[test]
fn consume_as_much_as_advertised() {
    proptest!(|((message_name, payload) in any_payload())| {
        match message_name {
            "ProtocolVersion" => assert_consumed_equal_frame_length_property::<ProtocolVersion>(payload),
            "SecurityListV37" => assert_consumed_equal_frame_length_property::<SecurityListV37>(payload),
            "SecurityChoiceV37" => assert_consumed_equal_frame_length_property::<SecurityChoiceV37>(payload),
            "SecurityChoiceV33" => assert_consumed_equal_frame_length_property::<SecurityChoiceV33>(payload),
            "SecurityResultV38" => assert_consumed_equal_frame_length_property::<SecurityResultV38>(payload),
            "SecurityResultV33" => assert_consumed_equal_frame_length_property::<SecurityResultV33>(payload),
            _ => panic!("Missing case"),
        }
    })
}

fn assert_amount_wrote_equal_frame_length_property<M>(message: M)
where
    M: core::fmt::Debug + Message + PartialEq,
{
    let expected_frame_length = message.frame_length();

    let mut dst = BytesMut::new();
    message.encode(&mut dst).expect("message payload");

    assert_eq!(dst.len(), expected_frame_length);
}

macro_rules! frame_length_tests {
    ($( $generator_name:ident; )+) => {
        $(
            #[test]
            fn $generator_name() {
                proptest!(|(message in ironvnc_proto_generators::$generator_name())| {
                    assert_amount_wrote_equal_frame_length_property(message);
                })
            }
        )+
    };
}

frame_length_tests! {
    protocol_version;
    security_list_v37;
    security_choice_v37;
    security_choice_v33;
    security_result_v38;
    security_result_v33;
}
