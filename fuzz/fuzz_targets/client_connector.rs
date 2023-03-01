#![no_main]

use bytes::{Bytes, BytesMut};
use ironvnc_session::client::ClientConnector;
use ironvnc_session::StateMachine as _;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: Input<'_>| {
    let Input { mut connector, payload } = input;

    let _ = connector.state().name();
    let _ = connector.version();
    let _ = connector.security_type();

    let next_frame_info = connector.next_frame_info(payload);

    let payload = Bytes::copy_from_slice(payload);
    let mut response = BytesMut::new();

    if connector.step(payload.clone(), &mut response).is_ok() {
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
