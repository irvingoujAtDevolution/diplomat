use core::any::Any;

use ironard_avc_transport::{ArdAvcSession, MASTER_KEY_LENGTH, MASTER_SALT_LENGTH};
use ironvnc_core::Secret;
use ironvnc_testsuite_extra::mock::MockArdAvcSocket;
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

enum ExpectedPacketKind {
    Rtp { network_packet_size: usize },
    Rtcp,
}

async fn read_message_and_assert_read_outcome(
    session: &mut ArdAvcSession,
    expected_kind: ExpectedPacketKind,
    expected_bytes: &'static [u8],
) {
    let before = OffsetDateTime::now_utc();
    let read_outcome = session.read_message().await.expect("failed to read a message");
    let after = OffsetDateTime::now_utc();

    match expected_kind {
        ExpectedPacketKind::Rtp { network_packet_size } => {
            assert!(read_outcome.is_rtp);
            assert_eq!(read_outcome.network_packet_size, network_packet_size);
        }
        ExpectedPacketKind::Rtcp => {
            assert!(!read_outcome.is_rtp);
            // We do not assert the network packet size for RTCP packets, because we don't use it in real code.
        }
    }

    assert!(
        before <= read_outcome.arrival_time && read_outcome.arrival_time <= after,
        "arrival_time {:?} is not in range [{:?}, {:?}]",
        read_outcome.arrival_time,
        before,
        after
    );
    assert_eq!(read_outcome.bytes.as_ref(), expected_bytes);
}

#[tokio::test]
async fn incoming_rtp_packet_is_decrypted() {
    let socket = MockArdAvcSocket::new().with_recv(&ENCRYPTED_RTP_PACKET);

    let mut session = ArdAvcSession::new(
        Box::new(socket),
        false,
        // A zeroed `send_master_key` is used because encryption is not part of this test.
        // It also ensures that decryption depends on the `recv_master_key`, as any mismatch
        // would cause the decrypted message assertion to fail.
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new(MASTER_KEY),
    )
    .await
    .expect("failed to create ARD AVC session");

    read_message_and_assert_read_outcome(
        &mut session,
        ExpectedPacketKind::Rtp {
            network_packet_size: RTP_PACKET_NETWORK_PACKET_SIZE_IPV4,
        },
        &DECRYPTED_RTP_PACKET,
    )
    .await;
}

#[tokio::test]
async fn incoming_rtp_packet_over_ipv6_is_decrypted() {
    let socket = MockArdAvcSocket::new().with_recv(&ENCRYPTED_RTP_PACKET);

    let mut session = ArdAvcSession::new(
        Box::new(socket),
        true,
        // A zeroed `send_master_key` is used because encryption is not part of this test.
        // It also ensures that decryption depends on the `recv_master_key`, as any mismatch
        // would cause the decrypted message assertion to fail.
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new(MASTER_KEY),
    )
    .await
    .expect("failed to create ARD AVC session");

    read_message_and_assert_read_outcome(
        &mut session,
        ExpectedPacketKind::Rtp {
            network_packet_size: RTP_PACKET_NETWORK_PACKET_SIZE_IPV6,
        },
        &DECRYPTED_RTP_PACKET,
    )
    .await;
}

#[tokio::test]
async fn incoming_rtcp_packet_is_decrypted() {
    let socket = MockArdAvcSocket::new().with_recv(&ENCRYPTED_RTCP_PACKET);

    let mut session = ArdAvcSession::new(
        Box::new(socket),
        false,
        // A zeroed `send_master_key` is used because encryption is not part of this test.
        // It also ensures that decryption depends on the `recv_master_key`, as any mismatch
        // would cause the decrypted message assertion to fail.
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new(MASTER_KEY),
    )
    .await
    .expect("failed to create ARD AVC session");

    read_message_and_assert_read_outcome(&mut session, ExpectedPacketKind::Rtcp, &DECRYPTED_RTCP_PACKET).await;
}

#[tokio::test]
async fn outgoing_rtcp_packet_is_encrypted() {
    let socket = MockArdAvcSocket::new();

    let mut session = ArdAvcSession::new(
        Box::new(socket),
        false,
        Secret::new(MASTER_KEY),
        // A zeroed `recv_master_key` is used because decryption is not part of this test.
        // It also ensures that encryption depends on the `send_master_key`, as any mismatch
        // would cause the encrypted message assertion to fail.
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
    )
    .await
    .expect("failed to create ARD AVC session");

    session
        .send_rtcp(&DECRYPTED_RTCP_PACKET)
        .await
        .expect("failed to send RTCP packet");

    let socket = session.into_socket();
    #[expect(clippy::as_conversions, reason = "upcasting to `dyn Any`")]
    let mock_socket = (socket.as_ref() as &dyn Any)
        .downcast_ref::<MockArdAvcSocket>()
        .unwrap();
    let sent_packets = mock_socket.sent_packets.borrow();

    assert_eq!(sent_packets.len(), 1);
    assert_eq!(sent_packets[0].as_ref(), &ENCRYPTED_RTCP_PACKET);
}

#[tokio::test]
async fn too_short_packet_is_rejected() {
    // Too short to be a valid RTP or RTCP packet.
    let socket = MockArdAvcSocket::new().with_recv(&[0x80]);

    let mut session = ArdAvcSession::new(
        Box::new(socket),
        false,
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
    )
    .await
    .expect("failed to create ARD AVC session");

    let result = session.read_message().await;

    assert!(result.is_err());
}

#[tokio::test]
async fn packet_with_invalid_version_is_rejected() {
    // Version is 1.
    let socket = MockArdAvcSocket::new().with_recv(&[0x40, 0]);

    let mut session = ArdAvcSession::new(
        Box::new(socket),
        false,
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
        Secret::new([0; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]),
    )
    .await
    .expect("failed to create ARD AVC session");

    let result = session.read_message().await;

    assert!(result.is_err());
}
