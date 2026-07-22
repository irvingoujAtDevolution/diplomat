use core::fmt::Debug;

use bytes::BytesMut;
use ironvnc_core::{DecodeOwned, WellDefinedPdu, WriteBuf};
use ironvnc_idrac_pdu::AccessMode;
use ironvnc_idrac_pdu::server_messages::{
    ClientListAuthKey, ConnectedClient, IDracServerMessage, IDracString, KeyboardLedStatus, SharingRequestApproved,
    StatisticsData,
};
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_session::SessionEvent;
use ironvnc_stream_filter::IdracFilter;
use ironvnc_testsuite_extra::mock::MockStream;
use ironvnc_tokio::FilteredStream;
use tokio::io::AsyncReadExt as _;

fn assert_encoded_expected_message<'a, T: WellDefinedPdu<'a> + Debug + PartialEq + DecodeOwned>(
    expected_message: T,
    out: &mut WriteBuf,
) {
    let decoded = T::decode_owned(out.filled()).unwrap();
    assert_eq!(expected_message, decoded);

    let leftover = out.filled()[decoded.frame_length()..].to_vec();
    out.clear();
    out.write_slice(&leftover);
}

#[tokio::test]
async fn filtered_stream_read_with_no_filters() {
    let inner = MockStream::new()
        .with(ProtocolVersion::V3_8)
        .with(IDracServerMessage::KeyboardLedStatus(KeyboardLedStatus {
            led_status: 1,
        }));
    let mut stream = FilteredStream::new(inner);

    let mut buf = BytesMut::with_capacity(1024);

    stream.read_buf(&mut buf).await.unwrap();
    stream.read_buf(&mut buf).await.unwrap();

    let mut out = WriteBuf::new();
    out.write_slice(&buf);

    assert_encoded_expected_message(ProtocolVersion::V3_8, &mut out);
    assert_encoded_expected_message(
        IDracServerMessage::KeyboardLedStatus(KeyboardLedStatus { led_status: 1 }),
        &mut out,
    );
}

#[tokio::test]
async fn filtered_stream_read_with_idrac_filter() {
    let inner = MockStream::new()
        .with(IDracServerMessage::KeyboardLedStatus(KeyboardLedStatus {
            led_status: 1,
        }))
        .with(ProtocolVersion::V3_8);
    let mut stream = FilteredStream::new(inner);
    stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut buf = BytesMut::with_capacity(1024);

    stream.read_buf(&mut buf).await.unwrap();

    let mut out = WriteBuf::new();
    out.write_slice(&buf);

    assert_encoded_expected_message(ProtocolVersion::V3_8, &mut out);
}

#[tokio::test]
async fn filtered_stream_read_with_filter_saves_events() {
    let inner = MockStream::new()
        .with(IDracServerMessage::SharingRequestApproved(SharingRequestApproved {
            approved_mode: AccessMode::DENY_ACCESS,
        }))
        .with(ProtocolVersion::V3_8);
    let mut stream = FilteredStream::new(inner);
    stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut buf = BytesMut::with_capacity(1024);

    stream.read_buf(&mut buf).await.unwrap();

    let mut out = WriteBuf::new();
    out.write_slice(&buf);

    assert_encoded_expected_message(ProtocolVersion::V3_8, &mut out);

    let mut session = stream
        .filters_mut()
        .get_mut(&IdracFilter::INTEREST)
        .unwrap()
        .take_virtual_session();

    let mut events_iter = session.ctx_mut().event_queue.tamper();

    assert_eq!(&mut SessionEvent::Terminate, events_iter.next().expect("Event"));
}

#[tokio::test]
async fn filtered_stream_read_one_packet_with_several_parts_with_filter() {
    let inner = MockStream::new()
        .with_split(
            IDracServerMessage::StatisticsData(StatisticsData {
                frame_rate: 60,
                packet_rate: 10,
                compression: 0,
            }),
            3,
        )
        .with(ProtocolVersion::V3_8);
    let mut stream = FilteredStream::new(inner);
    stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut buf = BytesMut::with_capacity(1024);

    stream.read_buf(&mut buf).await.unwrap();

    let mut out = WriteBuf::new();
    out.write_slice(&buf);

    assert_encoded_expected_message(ProtocolVersion::V3_8, &mut out);
}

#[tokio::test]
async fn filtered_stream_read_several_messages_in_one_poll_with_filter() {
    let inner = MockStream::new()
        .with(IDracServerMessage::StatisticsData(StatisticsData {
            frame_rate: 60,
            packet_rate: 10,
            compression: 0,
        }))
        .concat_to_last(ProtocolVersion::V3_8);
    let mut stream = FilteredStream::new(inner);
    stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut buf = BytesMut::with_capacity(1024);

    stream.read_buf(&mut buf).await.unwrap();

    let mut out = WriteBuf::new();
    out.write_slice(&buf);

    assert_encoded_expected_message(ProtocolVersion::V3_8, &mut out);
}

#[tokio::test]
async fn filtered_stream_read_not_enough_bytes_to_get_frame_len_with_filter() {
    // This test verifies how the stream handles a case where the frame size cannot
    // be determined from the first received message.
    let inner = MockStream::new()
        .with_split(
            IDracServerMessage::KeyboardLedStatus(KeyboardLedStatus { led_status: 0 }),
            2,
        )
        .with(ProtocolVersion::V3_8);
    let mut stream = FilteredStream::new(inner);
    stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut buf = BytesMut::with_capacity(1024);

    stream.read_buf(&mut buf).await.unwrap();

    let mut out = WriteBuf::new();
    out.write_slice(&buf);

    assert_encoded_expected_message(ProtocolVersion::V3_8, &mut out);
}

#[tokio::test]
async fn filtered_stream_read_message_bigger_than_initial_buffer_with_filter() {
    // Internal stream buffer initial size is 512 bytes.
    let inner = MockStream::new()
        .with(IDracServerMessage::ClientListAuthKey(ClientListAuthKey {
            auth_key: 0,
            key2: [0; 32],
            client_id: 0,
            user_prev: 0,
            user_name: IDracString([0; 256]),
            ip_address: IDracString([0; 64]),
            connected_clients: vec![ConnectedClient {
                client_id: 1,
                user_name: IDracString([0; 256]),
                ip_address: IDracString([0; 64]),
            }],
        }))
        .with(ProtocolVersion::V3_8);
    let mut stream = FilteredStream::new(inner);
    stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut buf = BytesMut::with_capacity(1024);

    stream.read_buf(&mut buf).await.unwrap();

    let mut out = WriteBuf::new();
    out.write_slice(&buf);

    assert_encoded_expected_message(ProtocolVersion::V3_8, &mut out);
}

#[tokio::test]
async fn filtered_stream_read_handle_unexpected_eof() {
    let inner = MockStream::new().with(IDracServerMessage::KeyboardLedStatus(KeyboardLedStatus {
        led_status: 0,
    }));

    let mut stream = FilteredStream::new(inner);
    stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut buf = BytesMut::with_capacity(1024);

    let result = stream.read_buf(&mut buf).await.err().unwrap();

    let expected_error = {
        #[expect(
            clippy::std_instead_of_core,
            reason = "`io` module as part of `core` is still in nightly
         (see https://github.com/rust-lang/rust/issues/154046), but clippy falsely complains about it"
        )]
        {
            std::io::ErrorKind::UnexpectedEof
        }
    };
    assert_eq!(result.kind(), expected_error);
}
