use ironvnc_pdu::client::{
    ClientCutText, FramebufferUpdateRequest, KeyEvent, MandatoryClientMessage, MouseButtonMask, OwnedClientCutText,
    OwnedMandatoryClientMessage, PointerEvent, SetEncodings, SetPixelFormat,
};
use ironvnc_pdu::handshake::{
    OwnedSecurityChoiceV33, OwnedSecurityListV37, OwnedSecurityResultV38, ProtocolVersion, SecurityChoiceV33,
    SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38, SecurityType,
};
use ironvnc_pdu::initialisation::{ClientInit, OwnedServerInit, ServerInit};
use ironvnc_pdu::pixel_format::{BitsPerPixel, PixelFormat};
use ironvnc_pdu::screen::{ExtendedDesktopSize, Screen, SetDesktopSize};
use ironvnc_pdu::security::{
    DhChallenge, MsLogon2DhChallenge, MsLogon2Response, VncAuthenticationChallenge, VncAuthenticationResponse,
};
use ironvnc_pdu::server::{
    Bell, Color, FramebufferUpdate, MandatoryServerMessage, OwnedServerCutText, ServerCutText, SetColorMapEntries,
};
use ironvnc_pdu::string::VncString;
use ironvnc_pdu::{Pdu as _, PduEncode, PduHint};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::AnyEncoding;

#[rustfmt::skip]
pub use encoding::{encoding_data, encoding_id, rectangle};
pub use security::{
    dh_challenge, dh_response, mslogon2_dh_challenge, mslogon2_response, vnc_authentication_challenge,
    vnc_authentication_response,
};

mod encoding;
mod security;

// NOTE: shrinking is disabled for big ranges strategies because
// the shrinking step can become quite slow otherwise.

pub fn vnc_string() -> impl Strategy<Value = VncString> {
    vec(any::<u8>(), 0..128).prop_map(VncString::from).no_shrink()
}

pub fn payload<M>(message: M) -> impl Strategy<Value = (M::Value, Vec<u8>)>
where
    M: Strategy,
    M::Value: PduEncode,
{
    message.prop_map(|message| {
        let mut buf = Vec::new();
        message.encode_buf(&mut buf).expect("message payload");
        (message, buf)
    })
}

pub fn any_payload() -> impl Strategy<Value = (&'static dyn PduHint, Vec<u8>)> {
    prop_oneof![
        payload(protocol_version()).prop_map(|(_, payload)| (ProtocolVersion::HINT, payload)),
        payload(security_list_v37()).prop_map(|(_, payload)| (SecurityListV37::HINT, payload)),
        payload(security_choice_v37()).prop_map(|(_, payload)| (SecurityChoiceV37::HINT, payload)),
        payload(security_choice_v33()).prop_map(|(_, payload)| (SecurityChoiceV33::HINT, payload)),
        payload(security_result_v38()).prop_map(|(_, payload)| (SecurityResultV38::HINT, payload)),
        payload(security_result_v33()).prop_map(|(_, payload)| (SecurityResultV33::HINT, payload)),
        payload(client_init()).prop_map(|(_, payload)| (ClientInit::HINT, payload)),
        payload(server_init()).prop_map(|(_, payload)| (ServerInit::HINT, payload)),
        payload(mandatory_client_message()).prop_map(|(_, payload)| (MandatoryClientMessage::HINT, payload)),
        payload(vnc_authentication_challenge()).prop_map(|(_, payload)| (VncAuthenticationChallenge::HINT, payload)),
        payload(vnc_authentication_response()).prop_map(|(_, payload)| (VncAuthenticationResponse::HINT, payload)),
        payload(dh_challenge()).prop_map(|(_, payload)| (DhChallenge::HINT, payload)),
        payload(mslogon2_dh_challenge()).prop_map(|(_, payload)| (MsLogon2DhChallenge::HINT, payload)),
        payload(mslogon2_response()).prop_map(|(_, payload)| (MsLogon2Response::HINT, payload)),
        payload(set_color_map_entries()).prop_map(|(_, payload)| (SetColorMapEntries::HINT, payload)),
        payload(bell()).prop_map(|(_, payload)| (Bell::HINT, payload)),
        payload(server_cut_text()).prop_map(|(_, payload)| (ServerCutText::HINT, payload)),
        payload(extended_desktop_size()).prop_map(|(_, payload)| (ExtendedDesktopSize::HINT, payload)),
        payload(set_desktop_size()).prop_map(|(_, payload)| (SetDesktopSize::HINT, payload))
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

pub fn valid_bits_per_pixel() -> impl Strategy<Value = BitsPerPixel> {
    prop_oneof![
        Just(BitsPerPixel::Bpp8),
        Just(BitsPerPixel::Bpp16),
        Just(BitsPerPixel::Bpp32),
    ]
}

pub fn pixel_format() -> impl Strategy<Value = PixelFormat> {
    (
        valid_bits_per_pixel(),
        prop::bool::ANY,
        prop::bool::ANY,
        prop::num::u8::ANY.no_shrink(),
        prop::num::u8::ANY.no_shrink(),
        prop::num::u8::ANY.no_shrink(),
    )
        .prop_map(
            |(bits_per_pixel, big_endian, true_color, red_shift, green_shift, blue_shift)| {
                let color_max = 2_u16.pow(bits_per_pixel as u32 / 4) - 1;

                PixelFormat {
                    bits_per_pixel,
                    depth: (bits_per_pixel as u8 / 4) * 3,
                    big_endian,
                    true_color,
                    red_max: color_max,
                    green_max: color_max,
                    blue_max: color_max,
                    red_shift,
                    green_shift,
                    blue_shift,
                }
            },
        )
}

pub fn server_init() -> impl Strategy<Value = OwnedServerInit> {
    (
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
        pixel_format(),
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

pub fn mandatory_client_message() -> impl Strategy<Value = OwnedMandatoryClientMessage> {
    prop_oneof![
        set_pixel_format().prop_map(MandatoryClientMessage::SetPixelFormat),
        set_encodings().prop_map(MandatoryClientMessage::SetEncodings),
        frame_buffer_update_request().prop_map(MandatoryClientMessage::FramebufferUpdateRequest),
        key_event().prop_map(MandatoryClientMessage::KeyEvent),
        pointer_event().prop_map(MandatoryClientMessage::PointerEvent),
        client_cut_text().prop_map(MandatoryClientMessage::ClientCutText),
    ]
}

pub fn set_pixel_format() -> impl Strategy<Value = SetPixelFormat> {
    pixel_format().prop_map(|pixel_format| SetPixelFormat { pixel_format })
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

pub fn frame_buffer_update_request() -> impl Strategy<Value = FramebufferUpdateRequest> {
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

pub fn client_cut_text() -> impl Strategy<Value = OwnedClientCutText> {
    vnc_string().prop_map(ClientCutText::new)
}

pub fn mandatory_server_message() -> impl Strategy<Value = MandatoryServerMessage<'static, AnyEncoding>> {
    prop_oneof![
        framebuffer_update().prop_map(|(_pixel_format, message)| MandatoryServerMessage::FramebufferUpdate(message)),
        set_color_map_entries().prop_map(MandatoryServerMessage::SetColorMapEntries),
        bell().prop_map(MandatoryServerMessage::Bell),
        server_cut_text().prop_map(MandatoryServerMessage::ServerCutText),
    ]
}

prop_compose! {
    pub fn framebuffer_update()
    (
        // big amount of rectangles will cause high memory usage and time consuming values generation
        number_of_rectangles in 1..64_usize,
        pixel_format in pixel_format(),
    )
    (
        rectangles in vec(rectangle(pixel_format.clone()), number_of_rectangles),
        pixel_format in Just(pixel_format),
    ) -> (PixelFormat, FramebufferUpdate<'static, AnyEncoding>) {
        // to decode the FramebufferUpdate message we need PixelFormat.
        // pixel_format is used for decoding testing
        (
            pixel_format,
            FramebufferUpdate {
                rectangles,
            }
        )
    }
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

pub fn server_cut_text() -> impl Strategy<Value = OwnedServerCutText> {
    vnc_string().prop_map(ServerCutText::new)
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
        (screeen_count in 0..10usize)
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
