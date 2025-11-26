use ironvnc_core::{Encode as _, GetHint as _, Hint, IntoOwned as _, PixelFormat, VncSlice};
use ironvnc_vmware_pdu::client_messages::{
    AudioAck, CacheInfo, CacheInfoFlags, ClientAcknowledge, ClientCaps, KeyEvent, PointerEvent2, ResolutionRequest,
    VmrcClientMessage,
};
use ironvnc_vmware_pdu::server_messages::{
    Audio, AudioMixer, CacheOperation, Heartbeat, OwnedVmrcCacheUpdate, OwnedVmrcServerMessage, SessionClose,
    VmrcAlphaCursorUpdateType, VmrcCacheUpdate, VmrcClassicCursorUpdateType, VmrcCursorState, VmrcCursorUpdate,
    VmrcKeyRepeatInfo, VmrcLedState, VmrcServerCaps, VmrcServerMessage, VmrcStampUpdate,
};
use proptest::collection::vec;
use proptest::prelude::prop;
use proptest::prop_oneof;
use proptest::strategy::Strategy;

use crate::rfb::payload;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(client_message()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(server_message()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(vmrc_cache_update()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(vmrc_led_state()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(vmrc_cursor_state()).prop_map(|(message, payload)| (message.hint(), payload)),
    ]
    .no_shrink()
}

pub fn client_message() -> impl Strategy<Value = VmrcClientMessage> {
    prop_oneof![
        client_caps().prop_map(VmrcClientMessage::Caps),
        key_event().prop_map(VmrcClientMessage::KeyEvent),
        audio_ack().prop_map(VmrcClientMessage::AudioAck),
        client_acknowledgment().prop_map(VmrcClientMessage::Acknowledge),
        cache_info().prop_map(VmrcClientMessage::CacheInfo),
        resolution_request().prop_map(VmrcClientMessage::ResolutionRequest),
        pointer_event_2().prop_map(VmrcClientMessage::PointerEvent2),
    ]
}

fn client_caps() -> impl Strategy<Value = ClientCaps> {
    prop::num::u32::ANY.prop_map(ClientCaps::from_bits_retain)
}

fn key_event() -> impl Strategy<Value = KeyEvent> {
    (prop::num::u16::ANY, prop::bool::ANY).prop_map(|(key, down_flag)| KeyEvent { key, down_flag })
}

fn audio_ack() -> impl Strategy<Value = AudioAck> {
    prop::num::i64::ANY.prop_map(|audio_timestamp| AudioAck { audio_timestamp })
}

pub fn server_message() -> impl Strategy<Value = OwnedVmrcServerMessage> {
    prop_oneof![
        vmrc_server_caps().prop_map(VmrcServerMessage::Caps),
        audio().prop_map(VmrcServerMessage::Audio),
        audio_mixer().prop_map(VmrcServerMessage::AudioMixer),
        heartbeat().prop_map(VmrcServerMessage::Heartbeat),
        session_close().prop_map(VmrcServerMessage::SessionClose)
    ]
}

fn vmrc_server_caps() -> impl Strategy<Value = VmrcServerCaps> {
    prop::num::u32::ANY.prop_map(VmrcServerCaps::from_bits_retain)
}

fn audio() -> impl Strategy<Value = Audio<'static>> {
    (0..32usize)
        .prop_flat_map(|size| {
            (
                prop::num::i32::ANY,
                prop::num::i32::ANY,
                prop::num::i32::ANY,
                prop::num::i32::ANY,
                prop::num::i64::ANY,
                prop::num::i32::ANY,
                vec(prop::num::u8::ANY, size).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(
            |(sample_rate, num_channels, sample_size, container_size, audio_timestamp, flags, data)| Audio {
                sample_rate,
                num_channels,
                sample_size,
                container_size,
                audio_timestamp,
                flags,
                data,
            },
        )
}

fn audio_mixer() -> impl Strategy<Value = AudioMixer> {
    (
        prop::num::i32::ANY,
        prop::num::i32::ANY,
        prop::num::i32::ANY,
        prop::num::i32::ANY,
    )
        .prop_map(|(channel_id, msg_type, data, flags)| AudioMixer {
            channel_id,
            msg_type,
            data,
            flags,
        })
}

fn client_acknowledgment() -> impl Strategy<Value = ClientAcknowledge> {
    (prop::num::i8::ANY, prop::num::i16::ANY).prop_map(|(request_id, render_time)| ClientAcknowledge {
        request_id,
        render_time,
    })
}

fn heartbeat() -> impl Strategy<Value = Heartbeat> {
    prop::num::i16::ANY.prop_map(|interval| Heartbeat { interval })
}

fn cache_info() -> impl Strategy<Value = CacheInfo> {
    (prop::num::u32::ANY, prop::num::i16::ANY, prop::num::u32::ANY).prop_map(
        |(flags, cache_size_entries, cache_size_kb)| CacheInfo {
            flags: CacheInfoFlags::from_bits(flags).expect("shouldn't fail with valid input"),
            cache_size_entries,
            cache_size_kb,
        },
    )
}

pub fn vmrc_cache_update() -> impl Strategy<Value = OwnedVmrcCacheUpdate> {
    prop_oneof![opcode_init(), opcode_begin(), opcode_end(), opcode_replay()]
}

fn opcode_init() -> impl Strategy<Value = OwnedVmrcCacheUpdate> {
    (prop::num::i16::ANY, prop::num::i16::ANY, prop::num::i16::ANY).prop_map(|(slot, length, cache_entries)| {
        VmrcCacheUpdate {
            operation: CacheOperation::Init { length, cache_entries },
            slot,
        }
    })
}

fn opcode_begin() -> impl Strategy<Value = OwnedVmrcCacheUpdate> {
    (0..100usize)
        .prop_flat_map(|length| {
            (
                prop::num::i16::ANY,
                vec(prop::num::u8::ANY, length).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(|(slot, data)| VmrcCacheUpdate {
            operation: CacheOperation::Begin { data },
            slot,
        })
}

fn opcode_end() -> impl Strategy<Value = OwnedVmrcCacheUpdate> {
    (0..100usize)
        .prop_flat_map(|length| {
            (
                prop::num::i16::ANY,
                vec(prop::num::u8::ANY, length).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(|(slot, data)| VmrcCacheUpdate {
            operation: CacheOperation::End { data },
            slot,
        })
}

fn opcode_replay() -> impl Strategy<Value = OwnedVmrcCacheUpdate> {
    (0..100usize)
        .prop_flat_map(|length| {
            (
                prop::num::i16::ANY,
                vec(prop::num::u8::ANY, length).prop_map(VncSlice::from_bytes),
            )
        })
        .prop_map(|(slot, data)| VmrcCacheUpdate {
            operation: CacheOperation::Replay { data },
            slot,
        })
}

fn session_close() -> impl Strategy<Value = SessionClose> {
    prop::num::i32::ANY.prop_map(|unknown| SessionClose { unknown })
}

pub fn vmrc_stamp_update() -> impl Strategy<Value = VmrcStampUpdate> {
    prop::num::i64::ANY.prop_map(|frame_time| VmrcStampUpdate { frame_time })
}

pub fn vmrc_key_repeat_info() -> impl Strategy<Value = VmrcKeyRepeatInfo> {
    (prop::num::i16::ANY, prop::num::i32::ANY, prop::num::i32::ANY)
        .prop_map(|(state, period, delay)| VmrcKeyRepeatInfo { state, period, delay })
}

pub fn vmrc_led_state() -> impl Strategy<Value = VmrcLedState> {
    prop::num::u32::ANY.prop_map(VmrcLedState::from_bits_retain)
}

pub fn vmrc_cursor_update(width: u16, height: u16, pixel_format: PixelFormat) -> impl Strategy<Value = Vec<u8>> {
    let size = usize::from(width * height * u16::from(pixel_format.bits_per_pixel.bytes_per_pixel()));

    #[expect(clippy::missing_panics_doc, reason = "the panic is not possible")]
    prop_oneof![classic_cursor_update(size), alpha_cursor_update(size)]
        .prop_map(move |cursor_update| cursor_update.encode_vec().expect("shouldn't fail"))
}

fn classic_cursor_update(size: usize) -> impl Strategy<Value = VmrcCursorUpdate<'static>> {
    (vec(prop::num::u8::ANY, size), vec(prop::num::u8::ANY, size)).prop_map(|(and_mask, xor_mask)| {
        VmrcCursorUpdate::Classic {
            inner: VmrcClassicCursorUpdateType::new(&and_mask, &xor_mask)
                .expect("shouldn't fail, since the length is identical"),
        }
        .into_owned()
    })
}

fn alpha_cursor_update(size: usize) -> impl Strategy<Value = VmrcCursorUpdate<'static>> {
    vec(prop::num::u8::ANY, size)
        .prop_map(VncSlice::from_bytes)
        .prop_map(|cursor_bytes| {
            VmrcCursorUpdate::Alpha {
                inner: VmrcAlphaCursorUpdateType::new(&cursor_bytes),
            }
            .into_owned()
        })
}

pub fn vmrc_cursor_state() -> impl Strategy<Value = VmrcCursorState> {
    prop::num::u16::ANY.prop_map(VmrcCursorState::from_bits_retain)
}

fn resolution_request() -> impl Strategy<Value = ResolutionRequest> {
    (prop::num::i16::ANY, prop::num::i16::ANY).prop_map(|(width, height)| ResolutionRequest { width, height })
}

fn pointer_event_2() -> impl Strategy<Value = PointerEvent2> {
    (
        prop::num::u8::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::i8::ANY,
        prop::num::i8::ANY,
    )
        .prop_map(
            |(is_absolute, mouse_x, mouse_y, mouse_button_mask, wheel_delta_x, wheel_delta_y)| PointerEvent2 {
                is_absolute,
                mouse_x,
                mouse_y,
                mouse_button_mask,
                wheel_delta_x,
                wheel_delta_y,
            },
        )
}
