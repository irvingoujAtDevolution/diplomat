use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptPlainCredentials, VeNCryptPlainCredentialsOwned, VeNCryptProtocolVersion,
    VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_pdu::string::VncStr;
use ironvnc_pdu::{Pdu, PduEncode, PduHint};
use proptest::collection::vec;
use proptest::prelude::*;

fn payload<M>(message: M) -> impl Strategy<Value = (M::Value, Vec<u8>)>
where
    M: Strategy,
    M::Value: PduEncode,
{
    message.prop_map(|message| {
        let mut buf = Vec::new();
        message.encode_buf(&mut buf).expect("message payload");
        (message, buf)
    })
}

pub fn any_payload() -> impl Strategy<Value = (&'static dyn PduHint, Vec<u8>)> {
    prop_oneof![
        payload(vencrypt_protocol_version()).prop_map(|(_, payload)| (VeNCryptProtocolVersion::HINT, payload)),
        payload(vencrypt_acknowledgment()).prop_map(|(_, payload)| (VeNCryptAcknowledgment::HINT, payload)),
        payload(vencrypt_security_type()).prop_map(|(_, payload)| (VeNCryptSecuritySubtype::HINT, payload)),
        payload(vencrypt_security_list()).prop_map(|(_, payload)| (VeNCryptSecuritySubtypeList::HINT, payload)),
        payload(vencrypt_plain()).prop_map(|(_, payload)| (VeNCryptPlainCredentials::HINT, payload)),
    ]
    .no_shrink()
}

prop_compose! {
    pub fn vencrypt_protocol_version()
        (
            major_version in any::<u8>(),
            minor_version in any::<u8>(),
        ) -> VeNCryptProtocolVersion {
        VeNCryptProtocolVersion {
            major_version,
            minor_version,
        }
    }
}

prop_compose! {
    pub fn vencrypt_acknowledgment()
        (
            ack in any::<u8>(),
        ) -> VeNCryptAcknowledgment {
        VeNCryptAcknowledgment {
            ack,
        }
    }
}

pub fn vencrypt_security_type() -> impl Strategy<Value = VeNCryptSecuritySubtype> {
    prop_oneof![
        Just(VeNCryptSecuritySubtype::Plain),
        Just(VeNCryptSecuritySubtype::TlsNone),
        Just(VeNCryptSecuritySubtype::TlsVnc),
        Just(VeNCryptSecuritySubtype::TlsPlain),
        Just(VeNCryptSecuritySubtype::X509None),
        Just(VeNCryptSecuritySubtype::X509Vnc),
        Just(VeNCryptSecuritySubtype::X509Plain),
        Just(VeNCryptSecuritySubtype::TlsSasl),
        Just(VeNCryptSecuritySubtype::X509Sasl),
    ]
}

prop_compose! {
    pub fn vencrypt_security_list()
        (size in 0..5usize)
        (
            security_subtypes in vec(vencrypt_security_type(), size)
        ) -> VeNCryptSecuritySubtypeList {
        VeNCryptSecuritySubtypeList {
            security_subtypes,
        }
    }
}

prop_compose! {
    pub fn vencrypt_plain()
        (   username_lenght in (0..20usize),
            password_length in (0..20usize),
        )
        (
            username in vec(any::<u8>(), username_lenght),
            password in vec(any::<u8>(), password_length),
        ) -> VeNCryptPlainCredentialsOwned {
        VeNCryptPlainCredentialsOwned {
            username: VncStr::from_bytes(username),
            password: VncStr::from_bytes(password),
        }
    }
}
