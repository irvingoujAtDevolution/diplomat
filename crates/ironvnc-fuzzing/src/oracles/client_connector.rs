use ironvnc_connector::Sequence as _;
use ironvnc_core::WriteBuf;

use crate::generators::client_connector::Input;

pub fn oracle(input: Input<'_>) {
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
            let frame_length = next_frame_info
                .frame_length(payload)
                .expect(
                    "`frame_length` failed find next frame info, \
            although `ClientConnector::step()` succeeded",
                )
                .expect("`frame_length` failed to find frame length, although `ClientConnector::step()` succeeded");
            assert!(payload.len() >= frame_length);
        }
    }
}
