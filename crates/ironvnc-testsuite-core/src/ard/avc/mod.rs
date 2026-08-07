use ironard_avc_pdu::{
    AggregationPacket, ArdAvc, ArdAvcMediaStreamAnswer, ArdAvcMediaStreamAnswerFlags, ArdAvcServerMediaStreamError,
    ArdAvcServerSettings, ArdAvcSettingsResponse, ArdAvcSettingsResponseFlags, ArdAvcSettingsVideoFlags, DecodingOrder,
    FecData, FragmentationNalu, FrameInfo, HevcHeader, HevcNalUnitType, MASK_END_OF_STREAM_SPECIAL,
    MASK_TEMP_ID_NONZERO_REQUIRED, MASK_TEMP_ID_ZERO_REQUIRED, NTP_UNIX_EPOCH_OFFSET, OwnedAggregationPacket,
    OwnedArdAvc, OwnedArdAvcSettingsResponse, TEMPORAL_ID_MAX_VALUE, VcMediaControlInfoFaceTimeVideo,
};
use ironvnc_core::{Secret, VncSlice};
use proptest::arbitrary::any;
use proptest::array::uniform16;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, prop};
use proptest::prop_oneof;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub fn ard_avc() -> impl Strategy<Value = OwnedArdAvc> {
    prop_oneof![
        ard_avc_settings().prop_map(ArdAvc::Settings),
        ard_avc_answer_message().prop_map(ArdAvc::AnswerMessage),
        ard_avc_media_stream_error().prop_map(ArdAvc::MediaStreamError),
    ]
}

fn ard_avc_settings() -> impl Strategy<Value = ArdAvcServerSettings> {
    (
        prop::num::u16::ANY,
        prop::num::u32::ANY,
        prop::num::u16::ANY,
        prop::num::u32::ANY,
        prop::num::u16::ANY,
        prop::num::u32::ANY,
        prop::num::u32::ANY,
        prop::num::u16::ANY,
        prop::array::uniform9(prop::num::u8::ANY),
    )
        .prop_map(
            |(version, flags, audio_port, audio_flags, video_port, video_flags, video2_flags, video2_port, unknown)| {
                ArdAvcServerSettings {
                    version,
                    flags,
                    audio_port,
                    audio_flags,
                    video_port,
                    video_flags: ArdAvcSettingsVideoFlags::from_bits_retain(video_flags),
                    video2_flags: ArdAvcSettingsVideoFlags::from_bits_retain(video2_flags),
                    video2_port,
                    unknown,
                }
            },
        )
}

fn ard_avc_answer_message() -> impl Strategy<Value = ArdAvcMediaStreamAnswer<'static>> {
    (0..5u16, 0..5u16, 0..5u16)
        .prop_flat_map(|(audio_stream_size, video_stream_size, video2_stream_size)| {
            (
                prop::num::u16::ANY,
                prop::num::u32::ANY,
                vec(prop::num::u8::ANY, usize::from(audio_stream_size)).prop_map(VncSlice::from),
                vec(prop::num::u8::ANY, usize::from(video_stream_size)).prop_map(VncSlice::from),
                vec(prop::num::u8::ANY, usize::from(video2_stream_size)).prop_map(VncSlice::from),
            )
        })
        .prop_map(
            |(version, message_flags, audio_stream, video_stream, video2_stream)| ArdAvcMediaStreamAnswer {
                version,
                message_flags: ArdAvcMediaStreamAnswerFlags::from_bits_retain(message_flags),
                audio_stream,
                video_stream,
                video2_stream,
            },
        )
}

fn ard_avc_media_stream_error() -> impl Strategy<Value = ArdAvcServerMediaStreamError> {
    (prop::num::u16::ANY, prop::num::u16::ANY, prop::num::u16::ANY).prop_map(
        |(message_flags, error_type, error_subcode)| ArdAvcServerMediaStreamError {
            message_flags,
            error_type,
            error_subcode,
        },
    )
}

pub fn ard_avc_settings_response() -> impl Strategy<Value = OwnedArdAvcSettingsResponse> {
    (0..5usize, 0..5usize)
        .prop_flat_map(|(audio_stream_offer_length, video_stream_offer_length)| {
            (
                prop::num::u16::ANY,
                prop::num::u32::ANY,
                uniform16(prop::num::u8::ANY),
                prop::array::uniform(prop::num::u8::ANY).prop_map(Secret::new),
                prop::array::uniform(prop::num::u8::ANY).prop_map(Secret::new),
                vec(prop::num::u8::ANY, audio_stream_offer_length).prop_map(VncSlice::from),
                prop::array::uniform(prop::num::u8::ANY).prop_map(Secret::new),
                prop::array::uniform(prop::num::u8::ANY).prop_map(Secret::new),
                vec(prop::num::u8::ANY, video_stream_offer_length).prop_map(VncSlice::from),
            )
        })
        .prop_map(
            |(
                unknown,
                flags,
                session_id,
                audio_encryption_key_viewer_server,
                audio_encryption_key_server_viewer,
                audio_stream_offer,
                video_encryption_key_viewer_server,
                video_encryption_key_server_viewer,
                video_stream_1_offer,
            )| {
                ArdAvcSettingsResponse {
                    unknown,
                    flags: ArdAvcSettingsResponseFlags::from_bits_retain(flags),
                    session_id: Uuid::from_bytes(session_id),
                    audio_encryption_key_viewer_server,
                    audio_encryption_key_server_viewer,
                    audio_stream_offer,
                    video_encryption_key_viewer_server,
                    video_encryption_key_server_viewer,
                    video_stream_1_offer,
                }
            },
        )
}

fn fec_data() -> impl Strategy<Value = FecData> {
    (0..=9usize)
        .prop_flat_map(|words| vec(prop::num::u8::ANY, words * 4))
        .prop_map(|data| FecData::new(&data).expect("data length is within MAX_FEC_DATA_SIZE and multiple of 4"))
}

pub fn vc_media_control_info_facetime_video() -> impl Strategy<Value = VcMediaControlInfoFaceTimeVideo> {
    // version occupies 2 bits, camera_status 6 bits, ltr_bits 4 bits
    (0..=3u8, 0..=0x3Fu8, 0..=0xFu8)
        .prop_flat_map(|(version, camera_status, ltr_bits)| {
            let ltr_timestamp = prop::option::of(prop::num::u32::ANY);

            // Frame info is only present when version == 2
            let frame_info = if version == 2 {
                prop::option::of((prop::num::u16::ANY, prop::num::u16::ANY).prop_map(
                    |(total_packets_per_frame, frame_sequence_number)| FrameInfo {
                        total_packets_per_frame,
                        frame_sequence_number,
                    },
                ))
                .boxed()
            } else {
                Just(None).boxed()
            };

            let fec_data = prop::option::of(fec_data());
            let probe_size = prop::option::of(prop::num::u32::ANY);

            (
                Just(version),
                Just(camera_status),
                Just(ltr_bits),
                ltr_timestamp,
                frame_info,
                fec_data,
                probe_size,
            )
        })
        .prop_map(
            |(version, camera_status, ltr_bits, ltr_timestamp, frame_info, fec_data, probe_size)| {
                VcMediaControlInfoFaceTimeVideo {
                    version,
                    camera_status,
                    ltr_bits,
                    ltr_timestamp,
                    frame_info,
                    fec_data,
                    probe_size,
                }
            },
        )
}

fn hevc_nalu_unit_type() -> impl Strategy<Value = HevcNalUnitType> {
    (0..64u8).prop_map(|id| HevcNalUnitType::from_id(id).expect("0..64 is the valid range of NAL unit type IDs"))
}

pub fn hevc_header() -> impl Strategy<Value = HevcHeader> {
    hevc_nalu_unit_type()
        .prop_flat_map(|nal_unit_type| {
            let temporal_id = match nal_unit_type.id() {
                // IRAP/VPS/SPS/PPS must have `temporal_id` = 0.
                id if (1u64 << id) & MASK_TEMP_ID_ZERO_REQUIRED != 0 => Just(0).boxed(),
                // Slice types must have `temporal_id` > 0.
                id if (1u64 << id) & MASK_TEMP_ID_NONZERO_REQUIRED != 0 => (1..=TEMPORAL_ID_MAX_VALUE).boxed(),
                // End-of-sequence/end-of-stream must have `temporal_id` = 0.
                id if (1u64 << id) & MASK_END_OF_STREAM_SPECIAL != 0 => Just(0).boxed(),
                // Others can be 0 or 1..=TEMPORAL_ID_MAX_VALUE.
                _ => (0..=TEMPORAL_ID_MAX_VALUE).boxed(),
            };

            (Just(nal_unit_type), temporal_id)
        })
        .prop_map(|(nal_unit_type, temporal_id)| HevcHeader {
            nal_unit_type,
            temporal_id,
        })
}

pub fn hevc_header_with_payload() -> impl Strategy<Value = (HevcHeader, VncSlice<'static>)> {
    (hevc_header(), vec(prop::num::u8::ANY, 0..5).prop_map(VncSlice::from))
}

pub fn fragmentation_nalu() -> impl Strategy<Value = FragmentationNalu> {
    (prop::bool::ANY, prop::bool::ANY, hevc_nalu_unit_type()).prop_map(|(is_start, is_end, fragment_nalu)| {
        FragmentationNalu {
            is_start,
            is_end,
            fragment_nalu,
        }
    })
}

pub fn fragmentation_nalu_with_temporal_id_and_payload()
-> impl Strategy<Value = (FragmentationNalu, u8, VncSlice<'static>)> {
    (
        hevc_header(),
        vec(prop::num::u8::ANY, 0..5),
        prop::bool::ANY,
        prop::bool::ANY,
    )
        .prop_map(|(hevc_header, payload_vec, is_start, is_end)| {
            let fragmentation_nalu = FragmentationNalu {
                is_start,
                is_end,
                fragment_nalu: hevc_header.nal_unit_type,
            };
            (fragmentation_nalu, hevc_header.temporal_id, VncSlice::from(payload_vec))
        })
}

pub fn decoding_order() -> impl Strategy<Value = DecodingOrder> {
    prop::num::u16::ANY.prop_map(|decoding_order| DecodingOrder { decoding_order })
}

pub fn ntp_timestamp_after_unix_epoch() -> impl Strategy<Value = u64> {
    (NTP_UNIX_EPOCH_OFFSET..=u64::from(u32::MAX))
        .prop_flat_map(|s| (Just(s << 32), any::<u32>()).prop_map(|(s, f)| s | u64::from(f)))
}

pub fn offset_date_time_after_unix_epoch_and_before_ntp_max_possible() -> impl Strategy<Value = OffsetDateTime> {
    #[expect(
        clippy::as_conversions,
        reason = "the value is `u32::MAX - NTP_UNIX_EPOCH_OFFSET = 0x7C55817F`, which fits into i64"
    )]
    let max_unix_seconds = (u64::from(u32::MAX) - NTP_UNIX_EPOCH_OFFSET) as i64;
    (0..=max_unix_seconds, 0i64..1_000_000_000).prop_map(|(seconds, nanoseconds)| {
        OffsetDateTime::UNIX_EPOCH + Duration::seconds(seconds) + Duration::nanoseconds(nanoseconds)
    })
}

#[expect(clippy::missing_panics_doc, reason = "panic is guaranteed not to be triggered")]
pub fn aggregation_packet() -> impl Strategy<Value = OwnedAggregationPacket> {
    let single_nalu_data = (0..5usize).prop_flat_map(|size| vec(prop::num::u8::ANY, size).prop_map(VncSlice::from));
    vec(single_nalu_data, 1..5)
        .prop_map(|nalus| AggregationPacket::new(nalus).expect("`nalus` contains at least 1 item"))
}
