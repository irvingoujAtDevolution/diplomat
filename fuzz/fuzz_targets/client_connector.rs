#![no_main]

use ironvnc_connector::client::ClientConnector;
use ironvnc_connector::Sequence as _;
use ironvnc_pdu::write_buf::WriteBuf;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: Input<'_>| {
    let Input { mut connector, payload } = input;

    let _ = connector.state().name();
    let _ = connector.version();
    let _ = connector.security_type();

    let next_frame_info = connector.next_frame_info();

    let mut buf = WriteBuf::new();

    if let Ok(response_len) = connector.step(payload, &mut buf) {
        assert_eq!(buf.filled_len(), response_len);

        if let Some(next_frame_info) = next_frame_info {
            // If we are able to run a step, then the PDU length has been found once and we should be able to repeat.
            let frame_length = next_frame_info.frame_length(payload).unwrap();
            assert!(payload.len() >= frame_length);
        }
    }
});

#[derive(arbitrary::Arbitrary, Debug)]
struct Input<'a> {
    connector: ClientConnector,
    payload: &'a [u8],
}
