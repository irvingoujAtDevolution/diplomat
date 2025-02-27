use ironvnc_core::VncString;
use proptest::collection::vec;
use proptest::prelude::{Strategy, prop};

pub fn filename() -> impl Strategy<Value = VncString> {
    vec(prop::char::range('A', 'z').prop_map(|char| char as u8), 0..128)
        .prop_map_into()
        .no_shrink()
}
