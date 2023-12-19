use ironvnc_core::{data_length_is_valid_for_rectangle, WriteCursor};
use ironvnc_rfc6143_pdu::server::MandatoryServerMessage;

use crate::generators::ServerMessage;

pub fn oracle(message: ServerMessage<'_>) {
    let context = &message.0;

    let expected_frame_length = message.frame_length();

    // Sanity check, if this fails, there is likely a bug in an implementation of the Arbitrary trait.
    assert!(is_valid_message(&message));

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);
    if message.encode_cursor(&mut cursor).is_ok() {
        assert_eq!(cursor.pos(), expected_frame_length);

        // The message is expected to be valid, check for additional properties

        let expected_length = ServerMessage::find_frame_length(&buf, context)
            .expect("find_frame_length shouldn't fail")
            .expect("frame length");
        assert_eq!(buf.len(), expected_length);

        let round_tripped_message = ServerMessage::decode_with_context(&buf, context).expect("message");
        assert_eq!(message.1, round_tripped_message);
    }
}

fn is_valid_message(message: &ServerMessage) -> bool {
    if let MandatoryServerMessage::FramebufferUpdate(framebuffer_update) = &message.1 {
        framebuffer_update
            .rectangles
            .iter()
            .all(|rect| data_length_is_valid_for_rectangle(message.0.encoding_set, rect, &message.0.pixel_format))
    } else {
        true
    }
}
