pub use ironultravnc_pdu::file_transfer::UltraFileTransfer;
use proptest::prelude::{Just, Strategy};
use proptest::prop_oneof;

pub fn ultra_file_transfer() -> impl Strategy<Value = UltraFileTransfer> {
    prop_oneof![
        Just(UltraFileTransfer::SessionStart),
        Just(UltraFileTransfer::SessionEnd)
    ]
}
