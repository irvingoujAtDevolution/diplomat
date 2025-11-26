use ironvnc_core::VncString;
use proptest::collection::vec;
use proptest::prelude::{Strategy, prop};

pub fn filename() -> impl Strategy<Value = VncString> {
    #[expect(clippy::missing_panics_doc, reason = "`char` is known to fit u8")]
    vec(
        prop::char::range('A', 'z').prop_map(|char| u8::try_from(char).expect("`char` is known to fit u8")),
        0..128,
    )
    .prop_map_into()
    .no_shrink()
}
