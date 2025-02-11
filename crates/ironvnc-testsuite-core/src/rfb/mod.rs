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
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, OwnedServerInit, ServerInit};
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge, VncAuthenticationResponse};
use ironvnc_rfc6143_pdu::server::{
    Bell, Color, FramebufferUpdate, OwnedFramebufferUpdate, ServerCutText, SetColorMapEntries,
};
use proptest::collection::vec;
use proptest::prelude::*;

#[rustfmt::skip]
pub use encoding::{encoding_data, encoding_id, rectangle};
pub use clipboard::{client_cut_text, client_cut_text_extended, server_cut_text, server_cut_text_extended};
use irontightvnc_pdu::{OwnedTightServerInit, TightClientMessage, TightEncoding, TightServerInit, TightServerMessage};
pub use security::{dh_challenge, dh_response, vnc_authentication_challenge, vnc_authentication_response};

mod clipboard;
mod encoding;
mod hextile;
mod security;
mod tight;

// NOTE: shrinking is disabled for big ranges strategies because the shrinking step can become quite slow otherwise.

pub fn vnc_string() -> impl Strategy<Value = VncString> {
    vec(any::<u8>(), 0..128).prop_map(VncString::from).no_shrink()
}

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
        payload(client_init()).prop_map(|(_, payload)| (ClientInit::HINT, payload)),
        payload(server_init()).prop_map(|(_, payload)| (ServerInit::HINT, payload)),
        payload(tight_server_init()).prop_map(|(_, payload)| (TightServerInit::HINT, payload)),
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
    (1_u8..2).prop_map(SecurityType::from).no_shrink()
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

pub fn client_init() -> impl Strategy<Value = ClientInit> {
    any::<bool>().prop_map(|shared_flag| ClientInit { shared_flag })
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
                let component_max = 2_u16.pow(u32::from(component_depth)) - 1;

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
        (Just(BitsPerPixel::Bpp16), 15_u8..=16),
        (Just(BitsPerPixel::Bpp32), 17_u8..=24)
    ]
    .prop_flat_map(|(bpp, max_depth)| {
        // This sub-strategy generates component depths satisfying the following relation:
        // red_depth + green_depth + blue_depth <= max_depth
        let components_depth = (5_u8..=(max_depth - 10).min(8))
            .prop_flat_map(move |red_depth| (Just(red_depth), 5_u8..=(max_depth - red_depth - 5).min(8)))
            .prop_flat_map(move |(red_depth, green_depth)| {
                (
                    Just(red_depth),
                    Just(green_depth),
                    5_u8..=(max_depth - red_depth - green_depth).min(8),
                )
            });

        (Just(bpp), components_depth, prop::bool::ANY)
    })
    .prop_map(|(bpp, (red_depth, green_depth, blue_depth), big_endian)| {
        let depth = red_depth + green_depth + blue_depth;

        // No overflow because: *_depth <= 8 and 2^8 <= 256 < u16::MAX
        let red_max = 2_u16.pow(u32::from(red_depth)) - 1;
        let green_max = 2_u16.pow(u32::from(green_depth)) - 1;
        let blue_max = 2_u16.pow(u32::from(blue_depth)) - 1;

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

pub fn server_init() -> impl Strategy<Value = OwnedServerInit> {
    (
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
        unsound_pixel_format(),
        vnc_string(),
    )
        .prop_map(
            |(framebuffer_width, framebuffer_height, pixel_format, name)| ServerInit {
                framebuffer_width,
                framebuffer_height,
                pixel_format,
                name,
            },
        )
}

pub fn tight_server_message() -> impl Strategy<Value = TightServerMessage> {
    prop_oneof![
        Just(TightServerMessage::FileListData),
        Just(TightServerMessage::FileDownloadData),
        Just(TightServerMessage::FileUploadCancel),
        Just(TightServerMessage::FileDownloadFailed),
        Just(TightServerMessage::EndOfContinuousUpdates),
        Just(TightServerMessage::GiiServerMessage),
    ]
}

pub fn tight_client_message() -> impl Strategy<Value = TightClientMessage> {
    prop_oneof![
        Just(TightClientMessage::FileListRequest),
        Just(TightClientMessage::FileDownloadRequest),
        Just(TightClientMessage::FileUploadRequest),
        Just(TightClientMessage::FileUploadData),
        Just(TightClientMessage::FileDownloadCancel),
        Just(TightClientMessage::FileUploadFailed),
        Just(TightClientMessage::FileCreateDirectoryRequest),
        Just(TightClientMessage::EnableContinuousUpdates),
        Just(TightClientMessage::VideoRectangleSelection),
        Just(TightClientMessage::GiiClientMessage),
    ]
}

pub fn tight_encoding() -> impl Strategy<Value = TightEncoding> {
    prop_oneof![
        Just(TightEncoding::Raw),
        Just(TightEncoding::CopyRect),
        Just(TightEncoding::Rre),
        Just(TightEncoding::CoRre),
        Just(TightEncoding::Hextile),
        Just(TightEncoding::ZLib),
        Just(TightEncoding::Tight),
        Just(TightEncoding::ZLibHex),
        Just(TightEncoding::JPEGQualityLevel),
        Just(TightEncoding::DesktopSize),
        Just(TightEncoding::LastRect),
        Just(TightEncoding::PointerPosition),
        Just(TightEncoding::Cursor),
        Just(TightEncoding::XCursor),
        Just(TightEncoding::CompressionLevel),
        Just(TightEncoding::Gii),
        Just(TightEncoding::JPEGFineGrainedQualityLevel),
        Just(TightEncoding::JPEGSubsamplingLevel),
    ]
}

prop_compose! {
    pub fn tight_server_init()
        (
            framebuffer_width in (1..u16::MAX).no_shrink(),
            framebuffer_height in (1..u16::MAX).no_shrink(),
            pixel_format in unsound_pixel_format(),
            name in vnc_string(),
            server_messages in vec(tight_server_message(), 0..10usize),
            client_messages in vec(tight_client_message(), 0..20usize),
            encodings in vec(tight_encoding(), 0..20usize),
        ) -> OwnedTightServerInit {
        TightServerInit {
            framebuffer_width,
            framebuffer_height,
            pixel_format,
            name,
            server_messages,
            client_messages,
            encodings,
        }
    }
}

pub fn set_pixel_format() -> impl Strategy<Value = SetPixelFormat> {
    unsound_pixel_format().prop_map(|pixel_format| SetPixelFormat { pixel_format })
}

prop_compose! {
    pub fn set_encodings()
        (number_of_encodings in 1..10usize)
        (
            encodings in vec(encoding_id(), number_of_encodings),
        ) -> SetEncodings {
        SetEncodings {
            encodings,
        }
    }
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

prop_compose! {
    pub fn framebuffer_update_with_pixel_format()
    (
        // Big amount of rectangles will cause high memory usage and time consuming values generation.
        number_of_rectangles in 1..3_usize,
        pixel_format in unsound_pixel_format(),
    )
    (
        rectangles in vec(rectangle(pixel_format), number_of_rectangles).prop_filter("LastRect should be the last rectangle in a message", |rect_vec| {
            if let Some(idx) = rect_vec.iter().position(|rect| rect.header.encoding_type == EncodingId::LAST_RECT) {
                rect_vec.len() - 1 == idx
            } else {
                true
            }
        }),
        pixel_format in Just(pixel_format),
    ) -> (PixelFormat, OwnedFramebufferUpdate) {
        // To decode the FramebufferUpdate message we need PixelFormat.
        // The `PixelFormat` is used for testing decoding logic.
        (
            pixel_format,
            FramebufferUpdate {
                rectangles,
            }
        )
    }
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

prop_compose! {
    pub fn set_color_map_entries()
        (len in 1..10_usize)
        (
            first_color in prop::num::u16::ANY,
            colors in vec(color(), len),
        ) -> SetColorMapEntries {
        SetColorMapEntries {
            first_color,
            colors,
        }
    }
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

prop_compose! {
    pub fn extended_desktop_size()
        (screeen_count in 0..10usize)
        (screens in vec(screen(), screeen_count))
    -> ExtendedDesktopSize {
        ExtendedDesktopSize {
            screens,
        }
    }
}

prop_compose! {
    pub fn set_desktop_size()
        (screeen_count in 0..3usize)
        (
            width in prop::num::u16::ANY.no_shrink(),
            height in prop::num::u16::ANY.no_shrink(),
            screens in vec(screen(), screeen_count),
        )
    -> SetDesktopSize {
         SetDesktopSize {
            width,
            height,
            screens,
        }
    }
}

pub fn desktop_size() -> impl Strategy<Value = DesktopSize> {
    Just(DesktopSize)
}

pub fn last_rect() -> impl Strategy<Value = LastRect> {
    Just(LastRect)
}

prop_compose! {
    pub fn enable_continuous_updates()
    (
        enable_flag in prop::bool::ANY.no_shrink(),
        x_position in prop::num::u16::ANY.no_shrink(),
        y_position in prop::num::u16::ANY.no_shrink(),
        width in prop::num::u16::ANY.no_shrink(),
        height in prop::num::u16::ANY.no_shrink(),
    )
    -> EnableContinuousUpdates {
         EnableContinuousUpdates {
            enable_flag,
            x_position,
            y_position,
            width,
            height,
        }
    }
}

pub fn end_of_continuous_updates() -> impl Strategy<Value = EndOfContinuousUpdates> {
    Just(EndOfContinuousUpdates)
}

prop_compose! {
    pub fn fence()
    (
        payload_length in 0..5usize,
    )
    (
        bit_shift in 0..16usize,
        payload in vec(prop::num::u8::ANY, payload_length),
    )
    -> OwnedFence {
         Fence {
            flags: FenceFlags::from_bits_retain(1 << bit_shift),
            payload: payload.into(),
        }
    }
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
