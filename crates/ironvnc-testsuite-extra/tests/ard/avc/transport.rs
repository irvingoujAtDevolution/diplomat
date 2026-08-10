use ironard_avc_transport::{ArdAvcSession, MASTER_KEY_LENGTH, MASTER_SALT_LENGTH};
use ironvnc_core::Secret;
use time::OffsetDateTime;

const MASTER_KEY: [u8; 46] = [
    0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x00, 0x01, 0x02,
    0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0xa0, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5,
    0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xab, 0xac, 0xad,
];

const DECRYPTED_RTP_PACKET: [u8; 28] = [
    0x80, 0x0f, 0x12, 0x34, 0xde, 0xca, 0xfb, 0xad, 0xca, 0xfe, 0xba, 0xbe, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab,
    0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab,
];
const ENCRYPTED_RTP_PACKET: [u8; 38] = [
    0x80, 0x0f, 0x12, 0x34, 0xde, 0xca, 0xfb, 0xad, 0xca, 0xfe, 0xba, 0xbe, 0xac, 0x3b, 0xca, 0x88, 0x14, 0x37, 0x57,
    0x83, 0x35, 0xc6, 0xd4, 0x57, 0xf1, 0xc3, 0x6b, 0xa7, 0x3d, 0x71, 0x48, 0x63, 0x90, 0x9b, 0xbf, 0x15, 0xac, 0xec,
];
const RTP_PACKET_NETWORK_PACKET_SIZE_IPV4: usize = DECRYPTED_RTP_PACKET.len()
    + 10 /* AES-256-CM-HMAC-SHA1-80 RTP auth tag size */ + 28 /* UDP IPv4 header size */;
const RTP_PACKET_NETWORK_PACKET_SIZE_IPV6: usize = DECRYPTED_RTP_PACKET.len()
    + 10 /* AES-256-CM-HMAC-SHA1-80 RTP auth tag size */ + 48 /* UDP IPv6 header size */;

const DECRYPTED_RTCP_PACKET: [u8; 24] = [
    0x81, 0xc8, 0x00, 0x0b, 0xca, 0xfe, 0xba, 0xbe, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab, 0xab,
    0xab, 0xab, 0xab, 0xab, 0xab,
];
const ENCRYPTED_RTCP_PACKET: [u8; 38] = [
    0x81, 0xc8, 0x00, 0x0b, 0xca, 0xfe, 0xba, 0xbe, 0x97, 0x04, 0x31, 0xdc, 0x4a, 0xe6, 0xd2, 0xaf, 0xd6, 0x54, 0xbf,
    0x90, 0xf4, 0x35, 0x44, 0x9e, 0x80, 0x00, 0x00, 0x01, 0xbf, 0x18, 0x18, 0x2d, 0xd1, 0x18, 0x81, 0x28, 0x78, 0xb1,
];

#[test]
fn incoming_rtp_packet_is_decrypted() {
    let mut session = ArdAvcSession::new(
        false,
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new(MASTER_KEY),
    )
    .expect("failed to create ARD AVC session");

    let before = OffsetDateTime::now_utc();
    let outcome = session
        .decrypt_received_packet(&ENCRYPTED_RTP_PACKET)
        .expect("failed to decrypt");
    let after = OffsetDateTime::now_utc();

    assert!(outcome.is_rtp);
    assert_eq!(outcome.network_packet_size, RTP_PACKET_NETWORK_PACKET_SIZE_IPV4);
    assert!(before <= outcome.arrival_time && outcome.arrival_time <= after);
    assert_eq!(outcome.bytes.as_ref(), &DECRYPTED_RTP_PACKET);
}

#[test]
fn incoming_rtp_packet_over_ipv6_is_decrypted() {
    let mut session = ArdAvcSession::new(
        true,
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new(MASTER_KEY),
    )
    .expect("failed to create ARD AVC session");

    let before = OffsetDateTime::now_utc();
    let outcome = session
        .decrypt_received_packet(&ENCRYPTED_RTP_PACKET)
        .expect("failed to decrypt");
    let after = OffsetDateTime::now_utc();

    assert!(outcome.is_rtp);
    assert_eq!(outcome.network_packet_size, RTP_PACKET_NETWORK_PACKET_SIZE_IPV6);
    assert!(before <= outcome.arrival_time && outcome.arrival_time <= after);
    assert_eq!(outcome.bytes.as_ref(), &DECRYPTED_RTP_PACKET);
}

#[test]
fn incoming_rtcp_packet_is_decrypted() {
    let mut session = ArdAvcSession::new(
        false,
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new(MASTER_KEY),
    )
    .expect("failed to create ARD AVC session");

    let before = OffsetDateTime::now_utc();
    let outcome = session
        .decrypt_received_packet(&ENCRYPTED_RTCP_PACKET)
        .expect("failed to decrypt");
    let after = OffsetDateTime::now_utc();

    assert!(!outcome.is_rtp);
    assert!(before <= outcome.arrival_time && outcome.arrival_time <= after);
    assert_eq!(outcome.bytes.as_ref(), &DECRYPTED_RTCP_PACKET);
}

#[test]
fn outgoing_rtcp_packet_is_encrypted() {
    let mut session = ArdAvcSession::new(
        false,
        Secret::new(MASTER_KEY),
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
    )
    .expect("failed to create ARD AVC session");

    let encrypted = session.encrypt_rtcp(&DECRYPTED_RTCP_PACKET).expect("failed to encrypt");

    assert_eq!(encrypted.as_slice(), &ENCRYPTED_RTCP_PACKET);
}

#[test]
fn too_short_packet_is_rejected() {
    let mut session = ArdAvcSession::new(
        false,
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
    )
    .expect("failed to create ARD AVC session");

    let result = session.decrypt_received_packet(&[0x80]);
    assert!(result.is_err());
}

#[test]
fn packet_with_invalid_version_is_rejected() {
    let mut session = ArdAvcSession::new(
        false,
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
    )
    .expect("failed to create ARD AVC session");

    let result = session.decrypt_received_packet(&[0x40, 0]);
    assert!(result.is_err());
}
