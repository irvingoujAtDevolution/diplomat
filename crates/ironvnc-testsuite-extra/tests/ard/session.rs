use core::fmt::Debug;

use aes::cipher::{Array, InOutBuf, KeyInit as _};
use cts::{Decrypt as _, EcbCs2};
use ironard_impl::{
    AES128_KEY_LEN, ARD_REQUEST_CLIPBOARD_SESSION_ID, ArdAutoPasteboardAction, ArdEncryptionContext, ArdLookupAction,
    ArdMagnifyAction, ArdPageSwipeAction, ArdRotationAction, ArdSessionVisibilityAction,
    EnableArdSessionEncryptionAction, MAX_CLIPBOARD_SIZE, SetViewerInfoAction, compress_ard_clipboard_data,
    decompress_ard_clipboard_data,
};
use ironard_pdu::{
    ARD_MSG_SERVER_FILE_COPY, ARD_MSG_SERVER_FILE_REQUEST_ID, ARD_SCROLL_WHEEL_EVENT_ID, ArdAutoPasteboard,
    ArdAutoPasteboardMode, ArdClientEncryption, ArdClipboardData, ArdClipboardFlavor, ArdClipboardItem, ArdDisplay,
    ArdDisplayInfo, ArdEncryptedInputEvent, ArdKeyEvent, ArdLookupEvent, ArdMagnifyEvent, ArdPageSwipeEvent,
    ArdPointerEvent, ArdRequestClipboard, ArdRotationEvent, ArdScrollWheelEvent, ArdSendClipboard,
    ArdServerClipboardResponse, ArdServerDragEvent, ArdServerEncryption, ArdServerEncryptionCommand,
    ArdSessionVisibility, ArdStateChange, ArdStateChangeEvent, ArdViewerInfo,
};
use ironvnc_clipboard_types::Clipboard;
use ironvnc_core::{
    DecodeOwned, Encode as _, Encoding as _, Error, PixelFormat, RectangleHeader, Secret, TypeTag as _, VncSlice,
    VncStr, WellDefinedPdu, WriteBuf,
};
use ironvnc_input::{Keysym, MouseButton, TouchPhase};
use ironvnc_rfc6143_impl::{
    CutTextAction, KeyAction, MouseButtonAction, MouseWheelAction, MovePointerAction, TouchWheelAction,
};
use ironvnc_rfc6143_pdu::client::{FramebufferUpdateRequest, MouseButtonMask, PointerEvent};
use ironvnc_rfc6143_pdu::server::{Bell, FramebufferUpdate, ServerCutText, SetColorMapEntries};
use ironvnc_session::SessionEvent;

use crate::ard::{ArdSessionBuilder, SessionKey};
use crate::common::{
    assert_encoded_expected_message, decode_encoded_message, session_digest_framebuffer_update, session_input_message,
    session_perform_action,
};

fn assert_gesture_header(message: impl ironvnc_core::Encode, expected: [u8; 8]) {
    let encoded = message.encode_vec().expect("gesture event should encode");
    assert_eq!(&encoded[..8], expected);
}

fn assert_encrypted_expected_message<'a, M>(
    expected_message: M,
    out: &mut WriteBuf,
    session_key: Secret<[u8; AES128_KEY_LEN]>,
) where
    M: WellDefinedPdu<'a> + Debug + PartialEq + DecodeOwned,
{
    type Aes128EcbEnc = EcbCs2<aes::Aes128>;

    let mut decoded = ArdEncryptedInputEvent::decode_owned(out.filled()).unwrap();

    let leftover = out.filled()[decoded.frame_length()..].to_vec();
    out.clear();
    out.write_slice(&leftover);

    let key = Array::try_from(session_key.as_ref().as_slice()).unwrap();

    let data = InOutBuf::from(decoded.encrypted_data.as_mut_slice());
    Aes128EcbEnc::new(&key)
        .decrypt_inout(data)
        .expect("should be able to decrypt ArdEncryptedInputEvent");

    let decoded = M::decode_owned(&decoded.encrypted_data).unwrap();

    pretty_assertions::assert_eq!(expected_message, decoded);
}

fn aes128_ecb_decrypt(session_key: SessionKey, payload: &mut [u8]) {
    type Aes128EcbDec = EcbCs2<aes::Aes128>;
    let key = Array::try_from(session_key.as_ref().as_slice()).unwrap();
    let inout = InOutBuf::from(payload);
    Aes128EcbDec::new(&key).decrypt_inout(inout).unwrap();
}

#[test]
fn handle_ard_display_info() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: ArdDisplayInfo::ID,
        },
        ArdDisplayInfo {
            width: 1,
            height: 1,
            version: 1,
            displays: vec![ArdDisplay {
                display_flags: Default::default(),
                pixel_format: PixelFormat::RGB888LE,
            }],
        },
        ready_to_process,
        &mut out,
    )
    .expect("ArdDisplayInfo should be handled");

    // At the moment we don't handle ArdDisplayInfo besides printing it via debug!()
    assert_eq!(out.filled_len(), 10);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_mouse_button_action() {
    let session_key: Secret<[u8; AES128_KEY_LEN]> = Default::default();

    let (mut session, ready_to_process) = ArdSessionBuilder::new().with_session_key(session_key.clone()).build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        MouseButtonAction {
            button: MouseButton::Middle,
            is_down: true,
        },
        ready_to_process,
        &mut out,
    )
    .expect("MouseButtonAction should be handled");

    assert_encrypted_expected_message(
        ArdPointerEvent {
            pointer: PointerEvent {
                button_mask: MouseButtonMask::RIGHT,
                x_position: 0,
                y_position: 0,
            },
            time_interval: 0,
        },
        &mut out,
        session_key,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_mouse_pointer_action() {
    let session_key: Secret<[u8; AES128_KEY_LEN]> = Default::default();

    let (mut session, ready_to_process) = ArdSessionBuilder::new().with_session_key(session_key.clone()).build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        MovePointerAction { x: 42, y: 42 },
        ready_to_process,
        &mut out,
    )
    .expect("MovePointerAction should be handled");

    assert_encrypted_expected_message(
        ArdPointerEvent {
            pointer: PointerEvent {
                button_mask: MouseButtonMask::from_bits(0).unwrap(),
                x_position: 42,
                y_position: 42,
            },
            time_interval: 0,
        },
        &mut out,
        session_key,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_key_action() {
    let session_key: Secret<[u8; AES128_KEY_LEN]> = Default::default();

    let (mut session, ready_to_process) = ArdSessionBuilder::new().with_session_key(session_key.clone()).build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        KeyAction {
            key: Keysym::A,
            is_down: true,
        },
        ready_to_process,
        &mut out,
    )
    .expect("KeyAction should be handled");

    assert_encrypted_expected_message(
        ArdKeyEvent {
            is_down: true,
            key: Keysym::A.raw(),
            apple_key: 0,
            time_interval: 0,
        },
        &mut out,
        session_key,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_server_drag_event() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_input_message(
        &mut session,
        ArdServerDragEvent {
            reserved: 0,
            session_id: 1,
            reserved2: 1,
            data: VncSlice::from_slice(&[]),
        },
        ready_to_process,
        &mut out,
    )
    .expect("ArdServerDragEvent should be handled");

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_mouse_wheel_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        MouseWheelAction {
            delta_line_x: 42.0,
            delta_line_y: 42.0,
        },
        ready_to_process,
        &mut out,
    )
    .expect("MouseWheelAction should be handled");

    assert_encoded_expected_message(
        ArdScrollWheelEvent {
            version: 1,
            tp: u16::from(ARD_SCROLL_WHEEL_EVENT_ID),
            delta_x: 42,
            delta_y: 42,
            delta_z: 0,
            fixed_delta_x: 0,
            fixed_delta_y: 0,
            fixed_delta_z: 0,
            point_delta_x: 0,
            point_delta_y: 0,
            point_delta_z: 0,
            scroll_phase: 0,
            momentum_phase: 0,
            scroll_count: 0,
            flags: 0,
            x: 0,
            y: 0,
        },
        &mut out,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_magnify_action_uses_scaled_pointer_position() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();
    let mut out = WriteBuf::new();

    session.ctx_mut().current_display_mut().scale_factor = 2.0;
    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        MovePointerAction { x: 42, y: 84 },
        ready_to_process,
        &mut out,
    )
    .expect("MovePointerAction should be handled");
    assert_eq!(session_events.len(), 0);
    out.clear();

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdMagnifyAction { scale_factor: 1.25 },
        ready_to_process,
        &mut out,
    )
    .expect("ArdMagnifyAction should be handled");

    assert_encoded_expected_message(
        ArdMagnifyEvent {
            scale_factor: 1.25,
            x: 21,
            y: 42,
        },
        &mut out,
    );
    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_rotation_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();
    let mut out = WriteBuf::new();

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdRotationAction { rotation: 0.5 },
        ready_to_process,
        &mut out,
    )
    .expect("ArdRotationAction should be handled");

    assert_encoded_expected_message(
        ArdRotationEvent {
            rotation: 0.5,
            x: 0,
            y: 0,
        },
        &mut out,
    );
    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_page_swipe_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();
    let mut out = WriteBuf::new();

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdPageSwipeAction {
            motion: 1,
            swipe_mask: 2,
            progress: 0.25,
            position_x: 3.0,
            position_y: 4.0,
            velocity_x: 5.0,
            velocity_y: 6.0,
            velocity_z: 7.0,
            flag_bits: 8,
            flavor: 9,
        },
        ready_to_process,
        &mut out,
    )
    .expect("ArdPageSwipeAction should be handled");

    assert_encoded_expected_message(
        ArdPageSwipeEvent {
            motion: 1,
            swipe_mask: 2,
            progress: 0.25,
            position_x: 3.0,
            position_y: 4.0,
            velocity_x: 5.0,
            velocity_y: 6.0,
            velocity_z: 7.0,
            flag_bits: 8,
            flavor: 9,
            mouse_x: 0,
            mouse_y: 0,
        },
        &mut out,
    );
    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_lookup_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();
    let mut out = WriteBuf::new();

    let (_, session_events) = session_perform_action(&mut session, ArdLookupAction, ready_to_process, &mut out)
        .expect("ArdLookupAction should be handled");

    assert_encoded_expected_message(ArdLookupEvent { x: 0, y: 0 }, &mut out);
    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_touch_wheel_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        TouchWheelAction {
            delta_pixel_x: 42.0,
            delta_pixel_y: 42.0,
            state: TouchPhase::Started,
        },
        ready_to_process,
        &mut out,
    )
    .expect("TouchWheelAction should be handled");

    assert_encoded_expected_message(
        ArdScrollWheelEvent {
            version: 1,
            tp: u16::from(ARD_SCROLL_WHEEL_EVENT_ID),
            delta_x: 42,
            delta_y: 42,
            delta_z: 0,
            fixed_delta_x: 0,
            fixed_delta_y: 0,
            fixed_delta_z: 0,
            point_delta_x: 0,
            point_delta_y: 0,
            point_delta_z: 0,
            scroll_phase: 0,
            momentum_phase: 1,
            scroll_count: 0,
            flags: 0,
            x: 0,
            y: 0,
        },
        &mut out,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

fn make_clipboard_data(text: &str) -> ArdClipboardData<'_> {
    ArdClipboardData {
        items: vec![ArdClipboardItem {
            identifier: VncStr::from_slice("public.utf8-plain-text".as_bytes()),
            flavor_flags: 0,
            flavors: vec![
                ArdClipboardFlavor {
                    tag_class: VncStr::from_slice("com.apple.ostype".as_bytes()),
                    tag_type: VncStr::from_slice("utf8".as_bytes()),
                },
                ArdClipboardFlavor {
                    tag_class: VncStr::from_slice("com.apple.nspboard-type".as_bytes()),
                    tag_type: VncStr::from_slice("NSStringPboardType".as_bytes()),
                },
            ],
            flavor_data: VncSlice::from_slice(text.as_bytes()),
        }],
    }
}

#[test]
fn compress_then_decompress() {
    let text = "test clipboard contents";
    let data = make_clipboard_data(text);

    let (compressed_data, decompressed_size) =
        compress_ard_clipboard_data(&data).expect("compress_ard_clipboard_data should succeed with valid params");

    let decompressed_data = decompress_ard_clipboard_data(compressed_data, decompressed_size)
        .expect("decompress_ard_clipboard_data should succeed with valid params");

    assert_eq!(data, decompressed_data);
}

#[test]
fn handle_cut_text_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let text = "test clipboard contents";
    let data = make_clipboard_data(text);

    let (_, uncompressed_size) =
        compress_ard_clipboard_data(&data).expect("compress_ard_clipboard_data should succeed with valid params");

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        CutTextAction { text: text.into() },
        ready_to_process,
        &mut out,
    )
    .expect("CutTextAction should be handled");

    let message: ArdSendClipboard<'_> = decode_encoded_message(&mut out);

    assert!(!message.promised);
    assert_eq!(message.uncompressed_size, uncompressed_size);

    let decompressed_data = decompress_ard_clipboard_data(message.compressed_data, message.uncompressed_size)
        .expect("decompressed_ard_clipboard_data should succeed, as message should contain valid compressed_data and uncompressed_size");

    assert_eq!(data, decompressed_data);

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn ignore_cut_text_action_with_text_too_long() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let text = "4".repeat(MAX_CLIPBOARD_SIZE + 1);

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(&mut session, CutTextAction { text }, ready_to_process, &mut out)
        .expect("CutTextAction with text too long should be handled");

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn ignore_ard_server_clipboard_response_zero_size() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_input_message(
        &mut session,
        ArdServerClipboardResponse {
            promised: true,
            session_id: 1,
            uncompressed_size: 0,
            compressed_data: VncSlice::from_slice(&[]),
        },
        ready_to_process,
        &mut out,
    )
    .expect("zero size ArdServerClipboardResponse should be handled");

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_server_clipboard_response() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let text = "test clipboard contents";
    let data = make_clipboard_data(text);

    let (compressed_data, uncompressed_size) =
        compress_ard_clipboard_data(&data).expect("compress_ard_clipboard_data should succeed with valid params");

    let mut out = WriteBuf::new();
    let (_, session_events) = session_input_message(
        &mut session,
        ArdServerClipboardResponse {
            promised: true,
            session_id: 1,
            uncompressed_size,
            compressed_data,
        },
        ready_to_process,
        &mut out,
    )
    .expect("ArdServerClipboardResponse should be handled");

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 1);
    assert_eq!(
        session_events[0],
        SessionEvent::Clipboard(Clipboard::new_text(text.into()))
    );
}

fn make_ard_viewer_info() -> Result<ArdViewerInfo, Error> {
    let info = ArdViewerInfo {
        version: 1,
        viewer_app_id: 1,
        viewer_app_major_version: 3,
        viewer_app_minor_version: 8,
        viewer_app_patch_version: 0,
        osx_major_version: 10,
        osx_minor_version: 15,
        osx_patch_version: 5,
        viewer_command: [0; 32],
    }
    .set_viewer_command_support(FramebufferUpdate::MESSAGE_TYPE, true)?
    .set_viewer_command_support(SetColorMapEntries::MESSAGE_TYPE, true)?
    .set_viewer_command_support(Bell::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ServerCutText::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ArdStateChange::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ArdServerClipboardResponse::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ArdServerDragEvent::MESSAGE_TYPE, true)?
    .set_viewer_command_support(ARD_MSG_SERVER_FILE_REQUEST_ID, true)?
    .set_viewer_command_support(ARD_MSG_SERVER_FILE_COPY, true)?;

    Ok(info)
}

#[test]
fn handle_set_viewer_info_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(&mut session, SetViewerInfoAction, ready_to_process, &mut out)
        .expect("SetViewerInfoAction should be handled");

    let message = make_ard_viewer_info().expect("make_ard_viewer_info should succeed");

    assert_encoded_expected_message(message, &mut out);

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn ard_session_visibility_pdu_encode_decode() {
    let bytes = [12, 0, 0, 0, 0, 4, b'L', b'o', b'c', b'k'];

    let decoded = ArdSessionVisibility::decode_owned(&bytes).expect("session visibility PDU should decode");
    assert_eq!(
        decoded,
        ArdSessionVisibility {
            show: false,
            text: VncSlice::from_slice(b"Lock"),
        }
    );
    assert_eq!(
        decoded.encode_vec().expect("session visibility PDU should encode"),
        bytes
    );
}

#[test]
fn handle_ard_session_visibility_actions() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();
    let mut out = WriteBuf::new();

    let (ready_to_process, session_events) = session_perform_action(
        &mut session,
        ArdSessionVisibilityAction::lock("Locked".to_owned()),
        ready_to_process,
        &mut out,
    )
    .expect("lock action should be handled");
    assert_encoded_expected_message(
        ArdSessionVisibility {
            show: false,
            text: VncSlice::from_slice(b"Locked"),
        },
        &mut out,
    );
    assert_eq!(session_events.len(), 0);

    let (_, session_events) = session_perform_action(
        &mut session,
        ArdSessionVisibilityAction::unlock(),
        ready_to_process,
        &mut out,
    )
    .expect("unlock action should be handled");
    assert_encoded_expected_message(
        ArdSessionVisibility {
            show: true,
            text: VncSlice::from_slice(b""),
        },
        &mut out,
    );
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_state_change() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_input_message(
        &mut session,
        ArdStateChange {
            flags: 0,
            event_type: ArdStateChangeEvent::USER_CLOSED_CONNECTION,
            data: VncSlice::from_slice(&[]),
        },
        ready_to_process,
        &mut out,
    )
    .expect("ArdStateChange should be handled");

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_state_change_pasteboard_updated() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_input_message(
        &mut session,
        ArdStateChange {
            flags: 0,
            event_type: ArdStateChangeEvent::SERVER_PASTEBOARD_UPDATED,
            data: VncSlice::from_slice(&[]),
        },
        ready_to_process,
        &mut out,
    )
    .expect("ArdStateChange should be handled");

    assert_encoded_expected_message(
        ArdRequestClipboard {
            promised: false,
            session_id: ARD_REQUEST_CLIPBOARD_SESSION_ID,
        },
        &mut out,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_auto_pasteboard_action_sync() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAutoPasteboardAction::sync(),
        ready_to_process,
        &mut out,
    )
    .expect("sync ArdAutoPasteboardAction should be handled");

    assert_encoded_expected_message(
        ArdAutoPasteboard {
            mode: ArdAutoPasteboardMode::Sync,
            reserved1: 0,
            reserved2: 0,
        },
        &mut out,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_auto_pasteboard_action_manual() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        ArdAutoPasteboardAction::manual(),
        ready_to_process,
        &mut out,
    )
    .expect("manual ArdAutoPasteboardAction should be handled");

    assert_encoded_expected_message(
        ArdAutoPasteboard {
            mode: ArdAutoPasteboardMode::Manual,
            reserved1: 0,
            reserved2: 0,
        },
        &mut out,
    );

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_enable_session_encryption_action() {
    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut out = WriteBuf::new();
    let (_, session_events) = session_perform_action(
        &mut session,
        EnableArdSessionEncryptionAction,
        ready_to_process,
        &mut out,
    )
    .expect("EnableArdSessionEncryptionAction should be handled");

    assert_encoded_expected_message(ArdClientEncryption::enable_server_messages_encryption(), &mut out);

    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 0);
}

#[test]
fn handle_ard_server_encryption() {
    let session_key: Secret<[u8; AES128_KEY_LEN]> = Default::default();

    let (mut session, ready_to_process) = ArdSessionBuilder::new().build();

    let mut key = Secret::new([139, 120, 71, 30, 160, 246, 14, 91, 89, 178, 230, 84, 183, 45, 93, 55]);
    let mut iv = Secret::new([84, 186, 113, 97, 156, 181, 64, 56, 9, 250, 174, 160, 60, 134, 233, 75]);

    let mut out = WriteBuf::new();
    let (_, session_events) = session_digest_framebuffer_update(
        &mut session,
        RectangleHeader {
            x_position: 0,
            y_position: 0,
            width: 0,
            height: 0,
            encoding_type: ArdServerEncryption::ID,
        },
        ArdServerEncryption {
            command: ArdServerEncryptionCommand::EnableServerMessagesEncryption,
            version: 1,
            key: key.clone(),
            iv: iv.clone(),
        },
        ready_to_process,
        &mut out,
    )
    .expect("ArdServerEncryption should be handled");

    assert_encoded_expected_message(
        FramebufferUpdateRequest {
            incremental: true,
            width: 1920,
            height: 1080,
            x_position: 0,
            y_position: 0,
        },
        &mut out,
    );

    aes128_ecb_decrypt(session_key.clone(), key.as_mut());
    aes128_ecb_decrypt(session_key, iv.as_mut());

    // We send second ArdClientEncryption in the SessionEvent::Callback.
    assert_eq!(out.filled_len(), 0);
    assert_eq!(session_events.len(), 2);
    matches!(session_events[0], SessionEvent::Callback(_));

    let SessionEvent::Custom(session_extension) = &session_events[1] else {
        panic!("Expected SessionEvent::Custom");
    };
    let ard_encryption_context = session_extension.downcast_ref::<ArdEncryptionContext>().unwrap();
    assert_eq!(ard_encryption_context.key(), &key);
    assert_eq!(ard_encryption_context.client_iv(), &iv);
}

#[test]
fn gesture_events_use_ard_wire_subtypes_and_sizes() {
    assert_gesture_header(
        ArdMagnifyEvent {
            scale_factor: 1.0,
            x: 0,
            y: 0,
        },
        [23, 0, 0, 16, 0, 1, 0, 3],
    );
    assert_gesture_header(
        ArdRotationEvent {
            rotation: 1.0,
            x: 0,
            y: 0,
        },
        [23, 0, 0, 16, 0, 1, 0, 5],
    );
    assert_gesture_header(
        ArdPageSwipeEvent {
            motion: 0,
            swipe_mask: 0,
            progress: 0.0,
            position_x: 0.0,
            position_y: 0.0,
            velocity_x: 0.0,
            velocity_y: 0.0,
            velocity_z: 0.0,
            flag_bits: 0,
            flavor: 0,
            mouse_x: 0,
            mouse_y: 0,
        },
        [23, 0, 0, 48, 0, 1, 0, 6],
    );
    assert_gesture_header(ArdLookupEvent { x: 0, y: 0 }, [23, 0, 0, 8, 0, 1, 0, 7]);
}
