#![no_main]

use ironvnc_connector::client::ClientConnector;
use ironvnc_connector::{NextFrameInfo, Sequence as _};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: Input<'_>| {
    let Input { mut connector, payload } = input;

    let _ = connector.state().name();
    let _ = connector.version();
    let _ = connector.security_type();

    let next_frame_info = connector.next_frame_info();

    let mut buf = Vec::new();

    if let Ok(response_len) = connector.step(payload, &mut buf) {
        assert!(buf.len() >= response_len);
        if let Some(next_frame_info) = next_frame_info {
            let frame_length = next_frame_info.frame_length(payload).expect("If we did a step, then the PDU length had been found. We should be able to repeat");
            assert!(payload.len() >= frame_length);
        }
    }
});

#[derive(arbitrary::Arbitrary, Debug)]
struct Input<'a> {
    connector: ClientConnector,
    payload: &'a [u8],
}
