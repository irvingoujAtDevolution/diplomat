use ironvnc_core::{BitsPerPixel, Encode, EncodingId, Hint, PixelFormat, SecurityType, StaticHint as _, VncString};
use ironvnc_rfbext_pdu::continuous_updates::{EnableContinuousUpdates, EndOfContinuousUpdates};
use ironvnc_rfbext_pdu::copy_rect::CopyRect;
use ironvnc_rfbext_pdu::desktop_name::{DesktopName, OwnedDesktopName};
use ironvnc_rfbext_pdu::fence::{Fence, FenceFlags, OwnedFence};
use ironvnc_rfbext_pdu::last_rect::LastRect;
use ironvnc_rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize, Screen, SetDesktopSize};
use ironvnc_rfc6143_pdu::client::{
    ClientCutText, FramebufferUpdateRequest, KeyEvent, MouseButtonMask, PointerEvent, SetEncodings, SetPixelFormat,
};
use ironvnc_rfc6143_pdu::handshake::{
    OwnedSecurityChoiceV33, OwnedSecurityListV37, OwnedSecurityResultV38, ProtocolVersion, SecurityChoiceV33,
    SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_rfc6143_pdu::initialisation::{Rfc6143ClientInit, Rfc6143OwnedServerInit, Rfc6143ServerInit, ServerInit};
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge, VncAuthenticationResponse};
use ironvnc_rfc6143_pdu::server::{
    Bell, Color, FramebufferUpdate, OwnedFramebufferUpdate, ServerCutText, SetColorMapEntries,
};
use proptest::collection::vec;
use proptest::prelude::*;
use proptest::strategy::LazyJust;
#[rustfmt::skip]
pub use encoding::{encoding_data, encoding_id, rectangle};
pub use clipboard::{client_cut_text, client_cut_text_extended, server_cut_text, server_cut_text_extended};
use ironard_impl::ArdServerInitDecoder;
use irontightvnc_impl::TightServerInitDecoder;
use ironvnc_connector::ServerInitDecoder;
use ironvnc_rfc6143_impl::Rfc6143ServerInitDecoder;
pub use security::{dh_challenge, dh_response, vnc_authentication_challenge, vnc_authentication_response};

use crate::tight::tight_server_init;

mod clipboard;
mod encoding;
mod hextile;
mod rre;
mod security;
mod tight;
// NOTE: shrinking is disabled for big ranges strategies because the shrinking step can become quite slow otherwise.

pub fn vnc_string() -> impl Strategy<Value = VncString> {
    vec(any::<u8>(), 0..128).prop_map(VncString::from).no_shrink()
}

/// # Panics
///
/// Panics if failed to encode `message`.
pub fn payload<M>(message: M) -> impl Strategy<Value = (M::Value, Vec<u8>)>
where
    M: Strategy,
    M::Value: Encode,
{
    message.prop_map(|message| {
        let buf = message.encode_vec().expect("message payload");
        (message, buf)
    })
}

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(protocol_version()).prop_map(|(_, payload)| (ProtocolVersion::HINT, payload)),
        payload(security_list_v37()).prop_map(|(_, payload)| (SecurityListV37::HINT, payload)),
        payload(security_choice_v37()).prop_map(|(_, payload)| (SecurityChoiceV37::HINT, payload)),
        payload(security_choice_v33()).prop_map(|(_, payload)| (SecurityChoiceV33::HINT, payload)),
        payload(security_result_v38()).prop_map(|(_, payload)| (SecurityResultV38::HINT, payload)),
        payload(security_result_v33()).prop_map(|(_, payload)| (SecurityResultV33::HINT, payload)),
        payload(client_init()).prop_map(|(_, payload)| (Rfc6143ClientInit::HINT, payload)),
        payload(rfc6143_server_init()).prop_map(|(_, payload)| (Rfc6143ServerInit::HINT, payload)),
        payload(set_pixel_format()).prop_map(|(_, payload)| (SetPixelFormat::HINT, payload)),
        payload(set_encodings()).prop_map(|(_, payload)| (SetEncodings::HINT, payload)),
        payload(framebuffer_update_request()).prop_map(|(_, payload)| (FramebufferUpdateRequest::HINT, payload)),
        payload(key_event()).prop_map(|(_, payload)| (KeyEvent::HINT, payload)),
        payload(pointer_event()).prop_map(|(_, payload)| (PointerEvent::HINT, payload)),
        payload(client_cut_text()).prop_map(|(_, payload)| (ClientCutText::HINT, payload)),
        payload(vnc_authentication_challenge()).prop_map(|(_, payload)| (VncAuthenticationChallenge::HINT, payload)),
        payload(vnc_authentication_response()).prop_map(|(_, payload)| (VncAuthenticationResponse::HINT, payload)),
        payload(dh_challenge()).prop_map(|(_, payload)| (DhChallenge::HINT, payload)),
        payload(set_color_map_entries()).prop_map(|(_, payload)| (SetColorMapEntries::HINT, payload)),
        payload(bell()).prop_map(|(_, payload)| (Bell::HINT, payload)),
        payload(server_cut_text()).prop_map(|(_, payload)| (ServerCutText::HINT, payload)),
        payload(extended_desktop_size()).prop_map(|(_, payload)| (ExtendedDesktopSize::HINT, payload)),
        payload(set_desktop_size()).prop_map(|(_, payload)| (SetDesktopSize::HINT, payload)),
        payload(desktop_size()).prop_map(|(_, payload)| (DesktopSize::HINT, payload)),
        payload(enable_continuous_updates()).prop_map(|(_, payload)| (EnableContinuousUpdates::HINT, payload)),
        payload(end_of_continuous_updates()).prop_map(|(_, payload)| (EndOfContinuousUpdates::HINT, payload)),
        payload(fence()).prop_map(|(_, payload)| (Fence::HINT, payload)),
        payload(copy_rect()).prop_map(|(_, payload)| (CopyRect::HINT, payload)),
        payload(desktop_name()).prop_map(|(_, payload)| (DesktopName::HINT, payload)),
        payload(last_rect()).prop_map(|(_, payload)| (LastRect::HINT, payload)),
    ]
    .no_shrink()
}

pub fn protocol_version() -> impl Strategy<Value = ProtocolVersion> {
    prop_oneof![
        Just(ProtocolVersion::V3_3),
        Just(ProtocolVersion::V3_7),
        Just(ProtocolVersion::V3_8),
    ]
    .no_shrink()
}

pub fn valid_security_type_v37() -> impl Strategy<Value = SecurityType> {
    (1..u8::MAX).prop_map(SecurityType::from).no_shrink()
}

pub fn valid_security_type_v33() -> impl Strategy<Value = SecurityType> {
    (1u8..2).prop_map(SecurityType::from).no_shrink()
}

pub fn security_list_v37() -> impl Strategy<Value = OwnedSecurityListV37> {
    prop_oneof![
        vec(valid_security_type_v37(), 1..3).prop_map(|security_types| SecurityListV37::Success { security_types }),
        vnc_string().prop_map(|reason| SecurityListV37::Failure { reason }),
    ]
}

pub fn security_choice_v37() -> impl Strategy<Value = SecurityChoiceV37> {
    valid_security_type_v37().prop_map(|security_type| SecurityChoiceV37 { security_type })
}

pub fn security_choice_v33() -> impl Strategy<Value = OwnedSecurityChoiceV33> {
    prop_oneof![
        valid_security_type_v33().prop_map(|security_type| SecurityChoiceV33::Success { security_type }),
        vnc_string().prop_map(|reason| SecurityChoiceV33::Failure { reason }),
    ]
}

pub fn security_result_v38() -> impl Strategy<Value = OwnedSecurityResultV38> {
    prop_oneof![
        Just(SecurityResultV38::Ok),
        vnc_string().prop_map(|reason| SecurityResultV38::Failed { reason }),
        vnc_string().prop_map(|reason| SecurityResultV38::FailedTooManyAttempts { reason }),
    ]
}

pub fn security_result_v33() -> impl Strategy<Value = SecurityResultV33> {
    prop_oneof![
        Just(SecurityResultV33::Ok),
        Just(SecurityResultV33::Failed),
        Just(SecurityResultV33::FailedTooManyAttempts),
    ]
}

pub fn client_init() -> impl Strategy<Value = Rfc6143ClientInit> {
    any::<bool>().prop_map(|shared_flag| Rfc6143ClientInit { shared_flag })
}

pub fn bits_per_pixel() -> impl Strategy<Value = BitsPerPixel> {
    prop_oneof![
        Just(BitsPerPixel::Bpp8),
        Just(BitsPerPixel::Bpp16),
        Just(BitsPerPixel::Bpp32),
    ]
}

/// Generates an arbitrary [`PixelFormat`] struct which could make no sense.
///
/// Typically good enough and faster than [`true_color_pixel_format`].
pub fn unsound_pixel_format() -> impl Strategy<Value = PixelFormat> {
    (
        bits_per_pixel(),
        prop::bool::ANY,
        prop::bool::ANY,
        prop::num::u8::ANY.no_shrink(),
        prop::num::u8::ANY.no_shrink(),
        prop::num::u8::ANY.no_shrink(),
    )
        .prop_map(
            |(bits_per_pixel, big_endian, true_color, red_shift, green_shift, blue_shift)| {
                let component_depth = bits_per_pixel.as_u8() / 4;
                let component_max = 2u16.pow(u32::from(component_depth)) - 1;

                PixelFormat {
                    bits_per_pixel,
                    depth: component_depth * 3,
                    big_endian,
                    true_color,
                    red_max: component_max,
                    green_max: component_max,
                    blue_max: component_max,
                    red_shift,
                    green_shift,
                    blue_shift,
                }
            },
        )
}

/// Generates a sound [`PixelFormat`] for true colors (no color map)
pub fn true_color_pixel_format() -> impl Strategy<Value = PixelFormat> {
    // See `PixelFormat` documentation for the rationale behind this strategy.
    prop_oneof![
        (Just(BitsPerPixel::Bpp8), Just(8)),
        (Just(BitsPerPixel::Bpp16), Just(16)),
        (Just(BitsPerPixel::Bpp32), Just(24))
    ]
    .prop_flat_map(|(bpp, max_depth)| {
        // This sub-strategy generates component depths satisfying the following relation:
        // red_depth + green_depth + blue_depth <= max_depth
        let components_depth = (1u8..=(max_depth - 2).min(8))
            .prop_flat_map(move |red_depth| (Just(red_depth), 1u8..=(max_depth - red_depth - 1).min(8)))
            .prop_flat_map(move |(red_depth, green_depth)| {
                (
                    Just(red_depth),
                    Just(green_depth),
                    1u8..=(max_depth - red_depth - green_depth).min(8),
                )
            });

        (Just(bpp), components_depth, prop::bool::ANY)
    })
    .prop_map(|(bpp, (red_depth, green_depth, blue_depth), big_endian)| {
        let depth = red_depth + green_depth + blue_depth;

        // No overflow because: *_depth <= 8 and 2^8 <= 256 < u16::MAX
        let red_max = 2u16.pow(u32::from(red_depth)) - 1;
        let green_max = 2u16.pow(u32::from(green_depth)) - 1;
        let blue_max = 2u16.pow(u32::from(blue_depth)) - 1;

        PixelFormat {
            bits_per_pixel: bpp,
            depth,
            big_endian,
            true_color: true,
            red_max,
            green_max,
            blue_max,
            red_shift: green_depth + blue_depth,
            green_shift: blue_depth,
            blue_shift: 0,
        }
    })
}

#[expect(
    clippy::as_conversions,
    reason = "`as` used here to help the compiler to infer target type"
)]
pub fn server_init_decoder() -> impl Strategy<Value = Box<dyn ServerInitDecoder>> {
    prop_oneof![
        LazyJust::new(|| Box::new(Rfc6143ServerInitDecoder) as Box<_>),
        LazyJust::new(|| Box::new(TightServerInitDecoder) as Box<_>),
        LazyJust::new(|| Box::new(ArdServerInitDecoder) as Box<_>),
    ]
}

#[expect(
    clippy::as_conversions,
    reason = "`as` used here to help the compiler to infer target type"
)]
pub fn server_init() -> impl Strategy<Value = Box<dyn ServerInit>> {
    prop_oneof![
        rfc6143_server_init().prop_map(|server_init| Box::new(server_init) as Box<_>),
        tight_server_init().prop_map(|server_init| Box::new(server_init) as Box<_>),
    ]
}

pub fn rfc6143_server_init() -> impl Strategy<Value = Rfc6143OwnedServerInit> {
    (
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
        unsound_pixel_format(),
        vnc_string(),
    )
        .prop_map(
            |(framebuffer_width, framebuffer_height, pixel_format, name)| Rfc6143ServerInit {
                framebuffer_width,
                framebuffer_height,
                pixel_format,
                name,
            },
        )
}

pub fn set_pixel_format() -> impl Strategy<Value = SetPixelFormat> {
    unsound_pixel_format().prop_map(|pixel_format| SetPixelFormat { pixel_format })
}

pub fn set_encodings() -> impl Strategy<Value = SetEncodings> {
    (1..10usize)
        .prop_flat_map(|number_of_encodings| vec(encoding_id(), number_of_encodings))
        .prop_map(|encodings| SetEncodings { encodings })
}

pub fn framebuffer_update_request() -> impl Strategy<Value = FramebufferUpdateRequest> {
    (
        prop::bool::ANY,
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
    )
        .prop_map(
            |(incremental, x_position, y_position, width, height)| FramebufferUpdateRequest {
                incremental,
                x_position,
                y_position,
                width,
                height,
            },
        )
}

pub fn key_event() -> impl Strategy<Value = KeyEvent> {
    (prop::bool::ANY, (1..u32::MAX).no_shrink()).prop_map(|(down_flag, key)| KeyEvent { down_flag, key })
}

pub fn mouse_button_mask() -> impl Strategy<Value = MouseButtonMask> {
    prop::num::u8::ANY.prop_map(MouseButtonMask::from_bits_retain)
}

pub fn pointer_event() -> impl Strategy<Value = PointerEvent> {
    (
        mouse_button_mask(),
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
    )
        .prop_map(|(button_mask, x_position, y_position)| PointerEvent {
            button_mask,
            x_position,
            y_position,
        })
}

pub fn framebuffer_update_with_pixel_format() -> impl Strategy<Value = (PixelFormat, OwnedFramebufferUpdate)> {
    // Big amount of rectangles will cause high memory usage and time consuming values generation.
    (1..3usize, unsound_pixel_format())
        .prop_flat_map(|(number_of_rectangles, pixel_format)| {
            (
                vec(rectangle(pixel_format), number_of_rectangles).prop_filter(
                    "LastRect should be the last rectangle in a message",
                    |rect_vec| {
                        if let Some(idx) = rect_vec
                            .iter()
                            .position(|rect| rect.header.encoding_type == EncodingId::LAST_RECT)
                        {
                            rect_vec.len() - 1 == idx
                        } else {
                            true
                        }
                    },
                ),
                Just(pixel_format),
            )
        })
        .prop_map(|(rectangles, pixel_format)| {
            // To decode the FramebufferUpdate message we need PixelFormat.
            // The `PixelFormat` is used for testing decoding logic.
            (pixel_format, FramebufferUpdate { rectangles })
        })
}

pub fn framebuffer_update() -> impl Strategy<Value = OwnedFramebufferUpdate> {
    framebuffer_update_with_pixel_format().prop_map(|(_pixel_format, message)| message)
}

pub fn color() -> impl Strategy<Value = Color> {
    (
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
    )
        .prop_map(|(red, green, blue)| Color { red, green, blue })
}

pub fn set_color_map_entries() -> impl Strategy<Value = SetColorMapEntries> {
    (1..10usize)
        .prop_flat_map(|len| (prop::num::u16::ANY, vec(color(), len)))
        .prop_map(|(first_color, colors)| SetColorMapEntries { first_color, colors })
}

pub fn bell() -> impl Strategy<Value = Bell> {
    Just(Bell)
}

pub fn screen() -> impl Strategy<Value = Screen> {
    (
        prop::num::u32::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u32::ANY.no_shrink(),
    )
        .prop_map(|(id, x_pos, y_pos, width, height, flags)| Screen {
            id,
            x_pos,
            y_pos,
            width,
            height,
            flags,
        })
}

pub fn extended_desktop_size() -> impl Strategy<Value = ExtendedDesktopSize> {
    (0..10usize)
        .prop_flat_map(|screen_count| vec(screen(), screen_count))
        .prop_map(|screens| ExtendedDesktopSize { screens })
}

pub fn set_desktop_size() -> impl Strategy<Value = SetDesktopSize> {
    (0..3usize)
        .prop_flat_map(|screen_count| {
            (
                prop::num::u16::ANY.no_shrink(),
                prop::num::u16::ANY.no_shrink(),
                vec(screen(), screen_count),
            )
        })
        .prop_map(|(width, height, screens)| SetDesktopSize { width, height, screens })
}

pub fn desktop_size() -> impl Strategy<Value = DesktopSize> {
    Just(DesktopSize)
}

pub fn last_rect() -> impl Strategy<Value = LastRect> {
    Just(LastRect)
}

pub fn enable_continuous_updates() -> impl Strategy<Value = EnableContinuousUpdates> {
    (
        prop::bool::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
        prop::num::u16::ANY.no_shrink(),
    )
        .prop_map(
            |(enable_flag, x_position, y_position, width, height)| EnableContinuousUpdates {
                enable_flag,
                x_position,
                y_position,
                width,
                height,
            },
        )
}

pub fn end_of_continuous_updates() -> impl Strategy<Value = EndOfContinuousUpdates> {
    Just(EndOfContinuousUpdates)
}

pub fn fence() -> impl Strategy<Value = OwnedFence> {
    (0..5usize)
        .prop_flat_map(|payload_length| (0..16usize, vec(prop::num::u8::ANY, payload_length)))
        .prop_map(|(bit_shift, payload)| Fence {
            flags: FenceFlags::from_bits_retain(1 << bit_shift),
            payload: payload.into(),
        })
}

pub fn copy_rect() -> impl Strategy<Value = CopyRect> {
    any::<(u16, u16)>().prop_map(|(src_x_position, src_y_position)| CopyRect {
        src_x_position,
        src_y_position,
    })
}

pub fn desktop_name() -> impl Strategy<Value = OwnedDesktopName> {
    vnc_string().prop_map(|name| DesktopName { name })
}
