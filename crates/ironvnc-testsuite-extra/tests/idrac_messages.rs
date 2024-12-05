use core::fmt::Debug;

use ironvnc_core::{DecodeOwned, PixelFormat, VncSlice, WellDefinedPdu, WriteBuf};
use ironvnc_idrac_impl::{IDracData, IDracPreset};
use ironvnc_idrac_pdu::client_messages::{
    Heartbeat, IDracClientMessage, IDracKey2Message, SharingApproval, SharingRequest as ClientSharingRequest,
};
use ironvnc_idrac_pdu::server_messages::{
    Chat as ServerChat, GracefulShutdown, IDracServerMessage, IDracString, Key2Request, SessionIsShared,
    SharingRequest as ServerSharingRequest, SharingRequestApproved, UserName,
};
use ironvnc_idrac_pdu::AccessMode;
use ironvnc_rfc6143_pdu::initialisation::ServerInit;
use ironvnc_session::{ChatEvent, ReadyToProcess, Session, SessionEvent, SessionResult};

const DEFAULT_IDRAC_DATA: IDracData = IDracData {
    vcsid2: [0; 24],
    request_shared_session: true,
    sharing_approval_mode: AccessMode::FULL_ACCESS,
};
const CLIENT_ID: u32 = 1;
const CLIENT_NAME: UserName = IDracString([1; 256]);

fn session_bootstrap(idrac_data: IDracData) -> (Session, ReadyToProcess) {
    let (mut session, must_poll) = Session::builder(ServerInit {
        framebuffer_width: 1,
        framebuffer_height: 1,
        pixel_format: PixelFormat::BPP32_COMMON,
        name: "".into(),
    })
    .with_preset(IDracPreset { data: idrac_data })
    .build();

    let ready_to_process = session.poll_end(must_poll);
    (session, ready_to_process)
}

fn session_input_message<'a>(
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

#[test]
fn idrac_server_message_handler_session_is_shared_request_shared_session_option_is_true_client_sends_sharing_request() {
    let (mut session, ready_to_process) = session_bootstrap(IDracData {
        vcsid2: [0; 24],
        request_shared_session: true,
        sharing_approval_mode: AccessMode::FULL_ACCESS,
    });
    let mut out = WriteBuf::new();

    // Server sends SessionIsShared message.
    let server_message = IDracServerMessage::SessionIsShared(SessionIsShared);
    session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client sends SharingRequest message.
    assert_encoded_expected_message(IDracClientMessage::SharingRequest(ClientSharingRequest), &mut out);
}

#[test]
fn idrac_server_message_handler_session_is_shared_request_shared_session_option_is_false_client_terminates() {
    let (mut session, ready_to_process) = session_bootstrap(IDracData {
        vcsid2: [0; 24],
        request_shared_session: false,
        sharing_approval_mode: AccessMode::FULL_ACCESS,
    });
    let session_events;
    let mut out = WriteBuf::new();

    // Server sends SessionIsShared message.
    let server_message = IDracServerMessage::SessionIsShared(SessionIsShared);
    (_, session_events) = session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client emits Terminate session event.
    let expected_event = SessionEvent::Terminate;
    assert_eq!(expected_event, session_events[0]);
}

#[test]
fn idrac_server_message_handler_sharing_request_sends_sharing_approval_with_specified_approval_type() {
    let approval_type = AccessMode::READ_ONLY_ACCESS;

    let (mut session, ready_to_process) = session_bootstrap(IDracData {
        vcsid2: [0; 24],
        request_shared_session: true,
        sharing_approval_mode: approval_type,
    });
    let mut out = WriteBuf::new();

    // Server sends SharingRequest message.
    let server_message = IDracServerMessage::SharingRequest(ServerSharingRequest {
        sender_client_id: CLIENT_ID,
        client_name: CLIENT_NAME,
    });
    session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client sends SharingApproval message.
    assert_encoded_expected_message(
        IDracClientMessage::SharingApproval(SharingApproval {
            approval_type,
            client_id: CLIENT_ID,
        }),
        &mut out,
    );
}

#[test]
fn idrac_server_message_handler_sharing_request_approved_deny_mode_client_terminates() {
    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_DATA);
    let session_events;
    let mut out = WriteBuf::new();

    // Server sends SharingRequestApproved message.
    let server_message = IDracServerMessage::SharingRequestApproved(SharingRequestApproved {
        approved_mode: AccessMode::DENY_ACCESS,
    });
    (_, session_events) = session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client emits Terminate session event.
    let expected_event = SessionEvent::Terminate;
    assert_eq!(expected_event, session_events[0]);
}

#[test]
fn idrac_server_message_handler_graceful_shutdown_no_response_from_client_reason_sends_heartbeat_message() {
    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_DATA);
    let mut out = WriteBuf::new();

    // Server sends GracefulShutdown message.
    let server_message = IDracServerMessage::GracefulShutdown(GracefulShutdown::NO_RESPONSE_FROM_CLIENT);
    session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client sends Heartbeat message.
    assert_encoded_expected_message(IDracClientMessage::Heartbeat(Heartbeat), &mut out);
}

#[test]
fn idrac_server_message_handler_chat_client_opens_chat_and_write_message() {
    let decoded_message: String = String::from("Hello!");
    let encoded_ut16_message: VncSlice = VncSlice::from(vec![
        0x00, 0x48, 0x00, 0x65, 0x00, 0x6C, 0x00, 0x6C, 0x00, 0x6F, 0x00, 0x21,
    ]);

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_DATA);
    let session_events;
    let mut out = WriteBuf::new();

    // Server sends Chat message.
    let server_message = IDracServerMessage::Chat(ServerChat {
        client_id: CLIENT_ID,
        client_name: CLIENT_NAME,
        message: encoded_ut16_message,
    });
    (_, session_events) = session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client emits Open and Message ChatEvent.
    assert_eq!(SessionEvent::Chat(ChatEvent::Open), session_events[0]);
    assert_eq!(
        SessionEvent::Chat(ChatEvent::Message(decoded_message)),
        session_events[1]
    );
}

#[test]
fn idrac_server_message_handler_key2_request_client_sends_vcsid2_key() {
    const VCSID2: [u8; 24] = [5; 24];
    let (mut session, ready_to_process) = session_bootstrap(IDracData {
        vcsid2: VCSID2,
        request_shared_session: true,
        sharing_approval_mode: AccessMode::FULL_ACCESS,
    });
    let mut out = WriteBuf::new();

    // Server sends Key2Request message.
    let server_message = IDracServerMessage::Key2Request(Key2Request);
    session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client sends Key2Message message.
    assert_encoded_expected_message(IDracKey2Message { key2: VCSID2 }, &mut out);
}
