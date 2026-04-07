use ironard_pdu::{ArdDisplay, ArdDisplay2, ArdDisplayInfo, ArdDisplayInfo2};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::rfb::unsound_pixel_format;

pub fn ard_display() -> impl Strategy<Value = ArdDisplay> {
    (prop::num::u32::ANY.no_shrink(), unsound_pixel_format()).prop_map(|(display_flags, pixel_format)| ArdDisplay {
        display_flags,
        pixel_format,
    })
}

pub fn ard_display_info() -> impl Strategy<Value = ArdDisplayInfo> {
    (1..3usize)
        .prop_flat_map(|displays_count| {
            (
                prop::num::u16::ANY,
                prop::num::u16::ANY,
                prop::num::u32::ANY,
                vec(ard_display(), displays_count),
            )
        })
        .prop_map(|(width, height, version, displays)| ArdDisplayInfo {
            width,
            height,
            version,
            displays,
        })
}

pub fn ard_display2() -> impl Strategy<Value = ArdDisplay2> {
    (
        (prop::num::u64::ANY.no_shrink(), prop::num::u64::ANY.no_shrink()),
        prop::num::u32::ANY.no_shrink(),
        (
            prop::num::u16::ANY.no_shrink(),
            prop::num::u16::ANY.no_shrink(),
            prop::num::u16::ANY.no_shrink(),
            prop::num::u16::ANY.no_shrink(),
        ),
        (
            prop::num::u16::ANY.no_shrink(),
            prop::num::u16::ANY.no_shrink(),
            prop::num::u16::ANY.no_shrink(),
            prop::num::u16::ANY.no_shrink(),
        ),
        prop::num::u32::ANY.no_shrink(),
        unsound_pixel_format(),
    )
        .prop_map(
            |(
                (backing_scale_factor, display_scale_factor),
                id,
                (top, left, bottom, right),
                (backing_top, backing_left, backing_bottom, backing_right),
                flags,
                pixel_format,
            )| ArdDisplay2 {
                #[expect(clippy::as_conversions, reason = "there is no other way to cast from u64 to f64")]
                backing_scale_factor: backing_scale_factor as f64,
                #[expect(clippy::as_conversions, reason = "there is no other way to cast from u64 to f64")]
                scale_factor: display_scale_factor as f64,
                id,
                top,
                left,
                bottom,
                right,
                backing_top,
                backing_left,
                backing_bottom,
                backing_right,
                flags,
                pixel_format,
            },
        )
}

pub fn ard_display_info2() -> impl Strategy<Value = ArdDisplayInfo2> {
    (1..3usize)
        .prop_flat_map(|displays_count| {
            (
                prop::num::u16::ANY,
                prop::num::u16::ANY,
                prop::num::u16::ANY,
                prop::num::u16::ANY,
                prop::num::u16::ANY,
                prop::num::u32::ANY,
                prop::num::u32::ANY,
                vec(ard_display2(), displays_count),
            )
        })
        .prop_map(
            |(
                version,
                global_display_width,
                global_display_height,
                global_backing_width,
                global_backing_height,
                id,
                flags,
                displays,
            )| {
                ArdDisplayInfo2 {
                    version,
                    global_display_width,
                    global_display_height,
                    global_backing_width,
                    global_backing_height,
                    id,
                    flags,
                    displays,
                }
            },
        )
}
