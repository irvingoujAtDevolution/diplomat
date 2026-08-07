use ironard_avc_pdu::VcMediaControlInfoFaceTimeVideo;
use ironvnc_core::Decode as _;

#[test]
fn parse_from_real_data() {
    let data = [
        0x93, 0x11, 0x00, 0x01, // = header (version=2, camera_status=0x13, ltr_bits=1, flags=HAS_FRAME_INFO).
        0x00, 0x07, 0x0d, 0x7f, // = frame info (total_packets_per_frame=7, frame_sequence_number=0xD7F).
    ];
    let parsed = VcMediaControlInfoFaceTimeVideo::decode(&data).unwrap();
    assert_eq!(parsed.version, 2);
    assert_eq!(parsed.camera_status, 0x13);
    assert_eq!(parsed.ltr_bits, 1);
    assert!(parsed.ltr_timestamp.is_none());
    assert!(parsed.fec_data.is_none());
    assert!(parsed.probe_size.is_none());

    let frame_info = parsed.frame_info.unwrap();
    assert_eq!(frame_info.frame_sequence_number, 0xD7F);
    assert_eq!(frame_info.total_packets_per_frame, 7);
}
