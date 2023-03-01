use ironvnc_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
    SecurityType,
};
use ironvnc_pdu::string::VncString;
use ironvnc_pdu::{PduDecode as _, PduEncode, PduHint};
use proptest::collection::vec;
use proptest::prelude::*;

pub fn vnc_string() -> impl Strategy<Value = VncString> {
    vec(any::<u8>(), 0..128).prop_map(VncString::from).no_shrink()
}

pub fn payload<M>(message: M) -> impl Strategy<Value = (M::Value, bytes::Bytes)>
where
    M: Strategy,
    M::Value: PduEncode,
{
    message.prop_map(|message| {
        let mut buf = bytes::BytesMut::new();
        message.encode(&mut buf).expect("message payload");
        (message, buf.freeze())
    })
}

pub fn any_payload() -> impl Strategy<Value = (&'static dyn PduHint, bytes::Bytes)> {
    prop_oneof![
        payload(protocol_version()).prop_map(|(_, payload)| (ProtocolVersion::HINT, payload)),
        payload(security_list_v37()).prop_map(|(_, payload)| (SecurityListV37::HINT, payload)),
        payload(security_choice_v37()).prop_map(|(_, payload)| (SecurityChoiceV37::HINT, payload)),
        payload(security_choice_v33()).prop_map(|(_, payload)| (SecurityChoiceV33::HINT, payload)),
        payload(security_result_v38()).prop_map(|(_, payload)| (SecurityResultV38::HINT, payload)),
        payload(security_result_v33()).prop_map(|(_, payload)| (SecurityResultV33::HINT, payload)),
    ]
    .no_shrink()
}

pub fn protocol_version() -> impl Strategy<Value = ProtocolVersion> {
    prop_oneof![
        Just(ProtocolVersion::V3_3),
        Just(ProtocolVersion::V3_7),
        Just(ProtocolVersion::V3_8),
    ]
    .no_shrink()
}

pub fn any_valid_security_type() -> impl Strategy<Value = SecurityType> {
    (1..u8::MAX).prop_map(SecurityType::from).no_shrink()
}

pub fn v33_valid_security_type() -> impl Strategy<Value = SecurityType> {
    (1u8..2).prop_map(SecurityType::from).no_shrink()
}

pub fn security_list_v37() -> impl Strategy<Value = SecurityListV37> {
    prop_oneof![
        vec(any_valid_security_type(), 1..3).prop_map(|security_types| SecurityListV37::Success { security_types }),
        vnc_string().prop_map(|reason| SecurityListV37::Failure { reason }),
    ]
}

pub fn security_choice_v37() -> impl Strategy<Value = SecurityChoiceV37> {
    any_valid_security_type().prop_map(|security_type| SecurityChoiceV37 { security_type })
}

pub fn security_choice_v33() -> impl Strategy<Value = SecurityChoiceV33> {
    prop_oneof![
        v33_valid_security_type().prop_map(|security_type| SecurityChoiceV33::Success { security_type }),
        vnc_string().prop_map(|reason| SecurityChoiceV33::Failure { reason }),
    ]
}

pub fn security_result_v38() -> impl Strategy<Value = SecurityResultV38> {
    prop_oneof![
        Just(SecurityResultV38::Ok),
        vnc_string().prop_map(|reason| SecurityResultV38::Failed { reason }),
        vnc_string().prop_map(|reason| SecurityResultV38::FailedTooManyAttempts { reason }),
    ]
}

pub fn security_result_v33() -> impl Strategy<Value = SecurityResultV33> {
    prop_oneof![
        Just(SecurityResultV33::Ok),
        Just(SecurityResultV33::Failed),
        Just(SecurityResultV33::FailedTooManyAttempts),
    ]
}
