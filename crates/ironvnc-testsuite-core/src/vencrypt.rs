use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptIdentCredentials, VeNCryptIdentCredentialsOwned, VeNCryptPlainCredentials,
    VeNCryptPlainCredentialsOwned, VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_core::{Hint, StaticHint as _, VncStr};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::rfb::payload;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(vencrypt_protocol_version()).prop_map(|(_, payload)| (VeNCryptProtocolVersion::HINT, payload)),
        payload(vencrypt_acknowledgment()).prop_map(|(_, payload)| (VeNCryptAcknowledgment::HINT, payload)),
        payload(vencrypt_security_type()).prop_map(|(_, payload)| (VeNCryptSecuritySubtype::HINT, payload)),
        payload(vencrypt_security_list()).prop_map(|(_, payload)| (VeNCryptSecuritySubtypeList::HINT, payload)),
        payload(vencrypt_plain()).prop_map(|(_, payload)| (VeNCryptPlainCredentials::HINT, payload)),
        payload(vencrypt_ident()).prop_map(|(_, payload)| (VeNCryptIdentCredentials::HINT, payload)),
    ]
    .no_shrink()
}

pub fn vencrypt_protocol_version() -> impl Strategy<Value = VeNCryptProtocolVersion> {
    (any::<u8>(), any::<u8>()).prop_map(|(major_version, minor_version)| VeNCryptProtocolVersion {
        major_version,
        minor_version,
    })
}

pub fn vencrypt_acknowledgment() -> impl Strategy<Value = VeNCryptAcknowledgment> {
    any::<u8>().prop_map(|ack| VeNCryptAcknowledgment { ack })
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
        Just(VeNCryptSecuritySubtype::Ident),
        Just(VeNCryptSecuritySubtype::TlsIdent),
        Just(VeNCryptSecuritySubtype::X509Ident),
    ]
}

pub fn vencrypt_security_list() -> impl Strategy<Value = VeNCryptSecuritySubtypeList> {
    (0..5usize)
        .prop_flat_map(|size| vec(vencrypt_security_type(), size))
        .prop_map(|security_subtypes| VeNCryptSecuritySubtypeList { security_subtypes })
}

pub fn vencrypt_plain() -> impl Strategy<Value = VeNCryptPlainCredentialsOwned> {
    (0..20usize, 0..20usize)
        .prop_flat_map(|(username_length, password_length)| {
            (vec(any::<u8>(), username_length), vec(any::<u8>(), password_length))
        })
        .prop_map(|(username, password)| VeNCryptPlainCredentialsOwned {
            username: VncStr::from_bytes(username),
            password: VncStr::from_bytes(password),
        })
}

pub fn vencrypt_ident() -> impl Strategy<Value = VeNCryptIdentCredentialsOwned> {
    (0..20usize)
        .prop_flat_map(|username_length| vec(any::<u8>(), username_length))
        .prop_map(|username| VeNCryptIdentCredentialsOwned {
            username: VncStr::from_bytes(username),
        })
}
