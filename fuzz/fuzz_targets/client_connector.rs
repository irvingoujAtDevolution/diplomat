#![no_main]

use ironvnc_connector::client::ClientConnector;
use ironvnc_connector::Sequence as _;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: Input<'_>| {
    let Input { mut connector, payload } = input;

    let _ = connector.state().name();
    let _ = connector.version();
    let _ = connector.security_type();

    let next_frame_info = connector.next_frame_info(payload);

    let mut buf = Vec::new();

    if let Ok(response_len) = connector.step(payload, &mut buf) {
        assert!(buf.len() >= response_len);
        let _ = next_frame_info.hint().expect("hint");
        let frame_length = next_frame_info.length().expect("frame length");
        assert!(payload.len() >= frame_length);
    }
});

#[derive(arbitrary::Arbitrary, Debug)]
struct Input<'a> {
    connector: ClientConnector,
    payload: &'a [u8],
}
