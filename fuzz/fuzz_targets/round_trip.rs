#![no_main]

use bytes::{Bytes, BytesMut};
use ironvnc_pdu::handshake::*;
use ironvnc_pdu::initialisation::{ClientInit, ServerInit};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|message: AnyMessage| {
    let mut dst = bytes::BytesMut::new();

    let expected_frame_length = message.frame_length();

    if let Ok(message_name) = message.encode(&mut dst) {
        assert_eq!(dst.len(), expected_frame_length);

        let mut src = dst.freeze();

        let expected_length = AnyMessage::find_frame_length(message_name, &src).expect("frame length");
        assert_eq!(src.len(), expected_length);

        let round_tripped_message = AnyMessage::decode(message_name, &mut src).expect("message");

        assert_eq!(message, round_tripped_message);
    }
});

macro_rules! wrapper {
    (enum $name:ident; with $( $msg_ty:ident, )+) => {
        #[derive(arbitrary::Arbitrary, Debug, PartialEq)]
        enum $name {
            $( $msg_ty($msg_ty), )+
        }

        impl $name {
            fn encode(&self, dst: &mut BytesMut) -> Result<&'static str, ironvnc_pdu::Error> {
                use ironvnc_pdu::{PduEncode as _, PduDecode as _};

                let name = match self {
                    $(
                        Self::$msg_ty(message) => {
                            message.encode(dst)?;
                            $msg_ty::HINT.as_str()
                        }
                    )+
                };

                Ok(name)
            }

            fn frame_length(&self) -> usize {
                use ironvnc_pdu::PduEncode as _;

                match self {
                    $(
                        Self::$msg_ty(message) => message.frame_length(),
                    )+
                }
            }

            fn decode(name: &str, src: &mut Bytes) -> Result<Self, ironvnc_pdu::Error> {
                use ironvnc_pdu::PduDecode as _;

                match name {
                    $(
                        _ if name == $msg_ty::HINT.as_str() => $msg_ty::decode(src).map(Self::$msg_ty),
                    )+
                    _ => panic!("unexpected case"),
                }
            }

            fn find_frame_length(name: &str, bytes: &[u8]) -> Result<usize, ironvnc_pdu::Error> {
                use ironvnc_pdu::PduDecode as _;

                match name {
                    $(
                        _ if name == $msg_ty::HINT.as_str() => $msg_ty::find_frame_length(bytes),
                    )+
                    _ => panic!("unexpected case"),
                }
            }
        }
    };
}

wrapper! {
    enum AnyMessage;
    with
        ProtocolVersion,
        SecurityListV37,
        SecurityChoiceV37,
        SecurityChoiceV33,
        SecurityResultV38,
        SecurityResultV33,
        ClientInit,
        ServerInit,
}
