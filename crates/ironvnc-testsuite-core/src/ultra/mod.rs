mod file_transfer;
mod mslogon2;

use ironultravnc_pdu::UltraAuthRepeat;
use ironultravnc_pdu::chat::{OwnedUltraChatMessage, UltraChatCommand};
use ironultravnc_pdu::mslogon2::{MsLogon2DhChallenge, MsLogon2Response};
use ironvnc_core::{GetHint as _, Hint, StaticHint as _};
use proptest::prelude::Strategy;
use proptest::prop_oneof;
use proptest::strategy::Just;

use crate::rfb::{payload, vnc_string};

#[rustfmt::skip]
pub use mslogon2::{mslogon2_dh_challenge, mslogon2_response};
pub use file_transfer::{drives, file_data, ultra_file_transfer};
use ironultravnc_pdu::file_transfer::UltraFileTransferHeaderResponse;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(mslogon2_dh_challenge()).prop_map(|(_, payload)| (MsLogon2DhChallenge::HINT, payload)),
        payload(mslogon2_response()).prop_map(|(_, payload)| (MsLogon2Response::HINT, payload)),
        payload(ultra_auth_repeat()).prop_map(|(_, payload)| (UltraAuthRepeat::HINT, payload)),
        payload(ultra_file_transfer()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(file_header_response()).prop_map(|(_, payload)| (UltraFileTransferHeaderResponse::HINT, payload)),
        payload(chat()).prop_map(|(message, payload)| (message.hint(), payload)),
    ]
    .no_shrink()
}

pub fn ultra_auth_repeat() -> impl Strategy<Value = UltraAuthRepeat> {
    Just(UltraAuthRepeat)
}

pub fn chat() -> impl Strategy<Value = OwnedUltraChatMessage> {
    prop_oneof![
        vnc_string().prop_map(OwnedUltraChatMessage::Text),
        prop_oneof![
            Just(UltraChatCommand::Open),
            Just(UltraChatCommand::Close),
            Just(UltraChatCommand::Finish),
        ]
        .prop_map(OwnedUltraChatMessage::Command)
    ]
}

pub fn file_header_response() -> impl Strategy<Value = UltraFileTransferHeaderResponse> {
    prop_oneof![
        #[expect(clippy::missing_panics_doc, reason = "the panic is not possible")]
        (0..u32::MAX - 1).prop_map(|file_size| UltraFileTransferHeaderResponse::accept(file_size)
            .expect("we pass correct values in range if 0..i32::MAX - 1 so I can't panic")),
        Just(UltraFileTransferHeaderResponse::reject())
    ]
}
