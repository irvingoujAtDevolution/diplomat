use ironvnc_core::WriteCursor;

use crate::generators::AnyMessage;

pub fn oracle(message: AnyMessage<'_>) {
    let expected_frame_length = message.frame_length();

    let mut buf = vec![0; expected_frame_length];
    let mut cursor = WriteCursor::new(&mut buf);

    if let Ok(message_name) = message.encode_cursor(&mut cursor) {
        assert_eq!(cursor.pos(), expected_frame_length);

        let expected_length = AnyMessage::find_frame_length(message_name, &buf)
            .expect("find_frame_length shouldn't fail")
            .expect("frame length");
        assert_eq!(buf.len(), expected_length);

        let round_tripped_message = AnyMessage::decode(message_name, &buf).expect("message");

        pretty_assertions::assert_eq!(message, round_tripped_message);
    }
}
