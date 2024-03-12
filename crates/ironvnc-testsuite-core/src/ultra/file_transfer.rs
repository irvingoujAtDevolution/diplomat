pub use ironultravnc_pdu::file_transfer::UltraFileTransfer;
use ironultravnc_pdu::file_transfer::{LocationRequest, OwnedUltraFileTransfer};
use proptest::prelude::{Just, Strategy};
use proptest::prop_oneof;

use crate::rfb::vnc_string;

pub fn ultra_file_transfer() -> impl Strategy<Value = OwnedUltraFileTransfer> {
    prop_oneof![
        Just(UltraFileTransfer::SessionStart),
        Just(UltraFileTransfer::SessionEnd),
        abort(),
        location_request().prop_map(UltraFileTransfer::DirectoryContentRequest)
    ]
}

fn location_request() -> impl Strategy<Value = LocationRequest<'static>> {
    prop_oneof![
        Just(LocationRequest::DrivesList),
        vnc_string().prop_map(LocationRequest::DirectoryContent)
    ]
}

pub fn abort() -> impl Strategy<Value = OwnedUltraFileTransfer> {
    (proptest::num::u32::ANY, proptest::num::u16::ANY)
        .prop_map(|(permission, version)| UltraFileTransfer::Abort { permission, version })
}
