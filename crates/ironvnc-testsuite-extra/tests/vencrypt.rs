use ironvencrypt_impl::{VeNCryptAuthIdentity, VeNCryptIdentSecurityHandshake, VeNCryptSecurityHandshake};
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_connector::Sequence as _;
use ironvnc_core::{Decode as _, Encode as _, Secret, WriteBuf};

#[test]
fn ident_handshake_sends_username_and_finishes() {
    let mut handshake =
        VeNCryptIdentSecurityHandshake::try_new(VeNCryptAuthIdentity::new(Some("username".into()), None)).unwrap();
    let mut output = WriteBuf::new();

    assert_eq!(handshake.step(&[], &mut output).unwrap(), 12);
    assert_eq!(output.filled(), b"\0\0\0\x08username");
    assert!(handshake.state().is_terminal());
}

#[test]
fn vencrypt_prefers_authenticated_subtypes_over_ident() {
    assert_eq!(
        select_security_subtype(vec![VeNCryptSecuritySubtype::Ident, VeNCryptSecuritySubtype::Plain]),
        VeNCryptSecuritySubtype::Plain
    );
    assert_eq!(
        select_security_subtype(vec![
            VeNCryptSecuritySubtype::X509Ident,
            VeNCryptSecuritySubtype::X509Vnc,
            VeNCryptSecuritySubtype::X509Plain,
        ]),
        VeNCryptSecuritySubtype::X509Plain
    );
}

fn select_security_subtype(security_subtypes: Vec<VeNCryptSecuritySubtype>) -> VeNCryptSecuritySubtype {
    let mut handshake = VeNCryptSecurityHandshake::new(VeNCryptAuthIdentity::new(
        Some("username".into()),
        Some(Secret::new("password".into())),
    ));
    let mut output = WriteBuf::new();

    handshake
        .step(
            &VeNCryptProtocolVersion {
                major_version: 0,
                minor_version: 2,
            }
            .encode_vec()
            .unwrap(),
            &mut output,
        )
        .unwrap();
    output.clear();

    handshake
        .step(&VeNCryptAcknowledgment { ack: 0 }.encode_vec().unwrap(), &mut output)
        .unwrap();

    handshake
        .step(
            &VeNCryptSecuritySubtypeList { security_subtypes }.encode_vec().unwrap(),
            &mut output,
        )
        .unwrap();

    VeNCryptSecuritySubtype::decode(output.filled()).unwrap()
}
