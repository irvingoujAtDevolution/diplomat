use core::fmt::Debug;

use ironvnc_core::{
    DecodeOwned, Encode, Encoding, Rectangle, RectangleHeader, VncSlice, WellDefinedPdu, WriteBuf, WriteCursor,
};
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;
use ironvnc_session::{ReadyToProcess, Session, SessionAction, SessionEvent, SessionResult};

pub(crate) fn session_digest_framebuffer_update<E: Encoding + Encode>(
    session: &mut Session,
    header: RectangleHeader,
    encoding_message: E,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let payload = encoding_message.encode_vec().unwrap();
    let mut encoding_data = vec![0; payload.len() + E::TAG_LENGTH];
    let mut cursor = WriteCursor::new(&mut encoding_data);
    E::write_data(&mut cursor, &payload).unwrap();

    let message = FramebufferUpdate {
        rectangles: vec![Rectangle {
            header,
            encoding_data: VncSlice::from(encoding_data),
        }],
    };

    let frame = message.encode_vec().unwrap();
    let must_poll = session.process_frame(&frame, out, ready_to_process).unwrap();

    let mut session_events = Vec::new();
    while let Some(event) = session.pop_event(&must_poll) {
        session_events.push(event);
    }

    let ready_to_process = session.poll_end(must_poll);
    Ok((ready_to_process, session_events))
}

pub(crate) fn decode_encoded_message<'a, T: WellDefinedPdu<'a> + Debug + DecodeOwned>(out: &mut WriteBuf) -> T {
    let decoded = T::decode_owned(out.filled()).unwrap();

    let leftover = out.filled()[decoded.frame_length()..].to_vec();
    out.clear();
    out.write_slice(&leftover);

    decoded
}

pub(crate) fn assert_encoded_expected_message<'a, T: WellDefinedPdu<'a> + Debug + PartialEq + DecodeOwned>(
    expected_message: T,
    out: &mut WriteBuf,
) {
    let decoded = decode_encoded_message(out);
    pretty_assertions::assert_eq!(expected_message, decoded);
}

pub(crate) fn session_perform_action(
    session: &mut Session,
    action: impl SessionAction,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let must_poll = session.process_action(action, out, ready_to_process)?;

    let mut session_events = Vec::new();
    while let Some(event) = session.pop_event(&must_poll) {
        session_events.push(event);
    }

    let ready_to_process = session.poll_end(must_poll);

    Ok((ready_to_process, session_events))
}

#[expect(single_use_lifetimes, reason = "Anonymous lifetimes in `impl Trait` are unstable")]
pub(crate) fn session_input_message<'a>(
    session: &mut Session,
    message: impl WellDefinedPdu<'a>,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let frame = message.encode_vec()?;
    let must_poll = session.process_frame(&frame, out, ready_to_process)?;

    let mut session_events = Vec::new();
    while let Some(event) = session.pop_event(&must_poll) {
        session_events.push(event);
    }

    let ready_to_process = session.poll_end(must_poll);
    Ok((ready_to_process, session_events))
}
