#![no_main]

use ironard_pdu::{
    ArdClientMessage, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdServerDragEvent,
};
use ironrealvnc_pdu::rsa_aes::{ChallengeExchange, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage};
use ironultravnc_pdu::mslogon2::{MsLogon2DhChallenge, MsLogon2Response};
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptPlainCredentials, VeNCryptProtocolVersion, VeNCryptSecuritySubtype,
    VeNCryptSecuritySubtypeList,
};
use ironvnc_core::WriteCursor;
use ironvnc_rfbext_pdu::screen::{ExtendedDesktopSize, Screen, SetDesktopSize};
use ironvnc_rfc6143_pdu::client::MandatoryClientMessage;
use ironvnc_rfc6143_pdu::handshake::*;
use ironvnc_rfc6143_pdu::initialisation::*;
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge, VncAuthenticationResponse};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|message: AnyMessage<'_>| {
    let expected_frame_length = message.frame_length();

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);

    if let Ok(message_name) = message.encode_cursor(&mut cursor) {
        assert_eq!(cursor.pos(), expected_frame_length);

        let expected_length = AnyMessage::find_frame_length(message_name, &buf).expect("frame length");
        assert_eq!(buf.len(), expected_length);

        let round_tripped_message = AnyMessage::decode(message_name, &buf).expect("message");

        assert_eq!(message, round_tripped_message);
    }
});

macro_rules! wrapper {
    (enum $name:ident $( < $lt:lifetime > )? ; with $( $msg_ty:ident $( < $variant_lt:lifetime > )?, )+) => {
        #[derive(arbitrary::Arbitrary, Debug, PartialEq)]
        enum $name $( < $lt > )? {
            $( $msg_ty ( $msg_ty $( < $variant_lt > )? ) ),+
        }

        impl $( < $lt > )? $name $( < $lt > )? {
            fn encode_cursor(&self, cursor: &mut WriteCursor<'_>) -> Result<&'static str, ironvnc_core::Error> {
                use ironvnc_core::{StaticName as _, PduEncode as _};

                let name = match self {
                    $(
                        Self::$msg_ty(message) => {
                            message.encode_cursor(cursor)?;
                            $msg_ty::NAME
                        }
                    )+
                };

                Ok(name)
            }

            fn frame_length(&self) -> usize {
                use ironvnc_core::PduEncode as _;

                match self {
                    $(
                        Self::$msg_ty(message) => message.frame_length(),
                    )+
                }
            }

            fn decode(name: &str, src: & $( $lt )? [u8]) -> Result<Self, ironvnc_core::Error> {
                use ironvnc_core::{StaticName as _, PduDecode as _};

                match name {
                    $(
                        _ if name == $msg_ty::NAME => $msg_ty::decode(src).map(Self::$msg_ty),
                    )+
                    _ => panic!("unexpected case"),
                }
            }

            fn find_frame_length(name: &str, bytes: &[u8]) -> Result<usize, ironvnc_core::Error> {
                use ironvnc_core::{StaticName as _, FindLength as _};

                match name {
                    $(
                        _ if name == $msg_ty::NAME => $msg_ty::find_frame_length(bytes),
                    )+
                    _ => panic!("unexpected case"),
                }
            }
        }
    };
}

wrapper! {
    enum AnyMessage<'a>;
    with
        ProtocolVersion,
        SecurityListV37<'a>,
        SecurityChoiceV37,
        SecurityChoiceV33<'a>,
        SecurityResultV38<'a>,
        SecurityResultV33,
        ClientInit,
        ServerInit<'a>,
        VncAuthenticationChallenge,
        VncAuthenticationResponse,
        DhChallenge<'a>,
        MsLogon2DhChallenge,
        MsLogon2Response,
        MandatoryClientMessage<'a>,
        ArdClientMessage,
        ArdDisplayInfo,
        ArdDisplayInfo2,
        ArdCursorImageAlpha<'a>,
        ArdCursorPosition,
        ArdServerDragEvent<'a>,
        PublicKeyExchange<'a>,
        ChallengeExchange<'a>,
        HashExchange,
        CredentialsSubtype,
        RsaAesMessage<'a>,
        VeNCryptProtocolVersion,
        VeNCryptAcknowledgment,
        VeNCryptSecuritySubtype,
        VeNCryptSecuritySubtypeList,
        VeNCryptPlainCredentials<'a>,
        Screen,
        ExtendedDesktopSize,
        SetDesktopSize,
}
