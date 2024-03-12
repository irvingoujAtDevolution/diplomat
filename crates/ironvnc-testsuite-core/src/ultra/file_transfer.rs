pub use ironultravnc_pdu::file_transfer::UltraFileTransfer;
use proptest::prelude::{Just, Strategy};
use proptest::prop_oneof;

pub fn ultra_file_transfer() -> impl Strategy<Value = UltraFileTransfer> {
    prop_oneof![
        Just(UltraFileTransfer::SessionStart),
        Just(UltraFileTransfer::SessionEnd),
        abort(),
    ]
}

pub fn abort() -> impl Strategy<Value = UltraFileTransfer> {
    (proptest::num::u32::ANY, proptest::num::u16::ANY)
        .prop_map(|(permission, version)| UltraFileTransfer::Abort { permission, version })
}
