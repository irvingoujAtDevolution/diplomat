use ironvnc_core::{DecodeWithContext as _, WriteCursor, data_length_is_valid_for_rectangle};
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;

use crate::generators::FramebufferUpdateMessage;

pub fn oracle(message: FramebufferUpdateMessage<'_>) {
    let context = &message.0;

    let expected_frame_length = message.frame_length();

    // Sanity check, if this fails, there is likely a bug in an implementation of the Arbitrary trait.
    assert!(is_valid_message(&message));

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);
    if message.encode_cursor(&mut cursor).is_ok() {
        assert_eq!(cursor.pos(), expected_frame_length);

        // The message is expected to be valid, check for additional properties

        let expected_length = FramebufferUpdateMessage::find_frame_length(&buf, context)
            .expect("find_frame_length shouldn't fail")
            .expect("frame length");
        assert_eq!(buf.len(), expected_length);

        let round_tripped_message = FramebufferUpdate::decode_with_context(&buf, context).expect("message");
        pretty_assertions::assert_eq!(message.1, round_tripped_message);
    }
}

fn is_valid_message(message: &FramebufferUpdateMessage<'_>) -> bool {
    message
        .1
        .rectangles
        .iter()
        .all(|rect| data_length_is_valid_for_rectangle(message.0.encoding_set, rect, &message.0.pixel_format))
}
