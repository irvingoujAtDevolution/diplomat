use core::fmt::Debug;
use std::io::Write;

use ironvnc_chat::action::ChatAction;
use ironvnc_core::{DecodeOwned, PixelFormat, VncSlice, VncStr, WellDefinedPdu, WriteBuf};
use ironvnc_idrac_impl::{
    BootOperationAction, ChatActive, IDracContext, IDracPreset, PowerOperationAction, UpdateStatisticsAction,
    VFlashBootAction,
};
use ironvnc_idrac_pdu::client_messages::{
    BootOperation, Chat, FocusOut, Heartbeat, IDracClientMessage, IDracKey2Message, IDracKeyEvent, PowerOperation,
    SharingApproval, SharingRequest as ClientSharingRequest, UpdateStatistics, VFlashBoot, WindowClose,
};
use ironvnc_idrac_pdu::server_messages::{
    Chat as ServerChat, GracefulShutdown, IDracServerMessage, IDracString, Key2Request, SessionIsShared,
    SharingRequest as ServerSharingRequest, SharingRequestApproved, UserName,
};
use ironvnc_idrac_pdu::{AccessMode, BootOption, PowerOption};
use ironvnc_input::Keysym;
use ironvnc_rfc6143_impl::KeyAction;
use ironvnc_rfc6143_pdu::initialisation::ServerInit;
use ironvnc_session::{ChatEvent, ReadyToProcess, Session, SessionAction, SessionEvent, SessionResult};

const DEFAULT_IDRAC_CONTEXT: IDracContext = IDracContext {
    vcsid2: [0; 24],
    client_id: Some(0),
    request_shared_session: true,
    sharing_approval_mode: AccessMode::FULL_ACCESS,
};
const CLIENT_ID: u32 = 1;
const CLIENT_NAME: UserName = IDracString([1; 256]);

fn session_bootstrap(ctx: IDracContext) -> (Session, ReadyToProcess) {
    let (mut session, must_poll) = Session::builder(ServerInit {
        framebuffer_width: 1,
        framebuffer_height: 1,
        pixel_format: PixelFormat::BPP32_COMMON,
        name: "".into(),
    })
    .with_preset(IDracPreset { ctx })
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

fn session_perform_action(
    session: &mut Session,
    action: impl SessionAction,
    ready_to_process: ReadyToProcess,
    out: &mut WriteBuf,
) -> SessionResult<ReadyToProcess> {
    let must_poll = session.process_action(action, out, ready_to_process)?;

    while session.pop_event(&must_poll).is_some() {}

    let ready_to_process = session.poll_end(must_poll);
    Ok(ready_to_process)
}

#[test]
fn idrac_server_message_handler_session_is_shared_request_shared_session_option_is_true_client_sends_sharing_request() {
    let (mut session, ready_to_process) = session_bootstrap(IDracContext {
        vcsid2: [0; 24],
        client_id: Some(0),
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
    let (mut session, ready_to_process) = session_bootstrap(IDracContext {
        vcsid2: [0; 24],
        client_id: Some(0),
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

    let (mut session, ready_to_process) = session_bootstrap(IDracContext {
        vcsid2: [0; 24],
        client_id: Some(0),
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
    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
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
    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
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

    let encoded_ut16_message = [0x48, 0x00, 0x65, 0x00, 0x6C, 0x00, 0x6C, 0x00, 0x6F, 0x00, 0x21, 0x00];

    let mut idrac_chat_message = [0u8; 512];
    let _ = idrac_chat_message
        .as_mut_slice()
        .write(encoded_ut16_message.as_slice())
        .expect("have enough space");

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let session_events;
    let mut out = WriteBuf::new();

    // Server sends Chat message.
    let server_message = IDracServerMessage::Chat(Box::new(ServerChat {
        client_id: CLIENT_ID,
        client_name: CLIENT_NAME,
        message: IDracString(idrac_chat_message),
    }));
    (_, session_events) = session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    // Check whether client emits Open and Message ChatEvent.
    assert_eq!(SessionEvent::Chat(ChatEvent::Open), session_events[0]);
    assert_eq!(
        SessionEvent::Chat(ChatEvent::Message(decoded_message)),
        session_events[1]
    );
}

#[test]
fn idrac_server_message_handler_chat_message_ignored_when_sender_id_self() {
    let encoded_ut16_message = [0x48, 0x00, 0x65, 0x00, 0x6C, 0x00, 0x6C, 0x00, 0x6F, 0x00, 0x21, 0x00];
    let client_id = 0;

    let mut idrac_chat_message = [0u8; 512];
    let _ = idrac_chat_message
        .as_mut_slice()
        .write(encoded_ut16_message.as_slice())
        .expect("have enough space");

    let (mut session, ready_to_process) = session_bootstrap(IDracContext {
        vcsid2: [0; 24],
        client_id: Some(client_id),
        request_shared_session: true,
        sharing_approval_mode: AccessMode::FULL_ACCESS,
    });
    let session_events;
    let mut out = WriteBuf::new();

    let server_message = IDracServerMessage::Chat(Box::new(ServerChat {
        client_id,
        client_name: CLIENT_NAME,
        message: IDracString(idrac_chat_message),
    }));
    (_, session_events) = session_input_message(&mut session, server_message, ready_to_process, &mut out).unwrap();

    assert!(session_events.is_empty());
}

#[test]
fn idrac_server_message_handler_key2_request_client_sends_vcsid2_key() {
    const VCSID2: [u8; 24] = [5; 24];
    let (mut session, ready_to_process) = session_bootstrap(IDracContext {
        vcsid2: VCSID2,
        client_id: Some(0),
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

#[test]
fn idrac_chat_action_message_client_sends_chat_message() {
    let test_message = String::from("Test");
    let test_message_encoded = VncSlice::from_slice(&[0x54, 0x00, 0x65, 0x00, 0x73, 0x00, 0x74, 0x00]);

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    // Perform ChatAction::Message.
    session_perform_action(
        &mut session,
        ChatAction::Message(test_message),
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Check whether client sends Chat message.
    assert_encoded_expected_message(
        IDracClientMessage::Chat(Chat {
            message: test_message_encoded,
        }),
        &mut out,
    );
}

#[test]
fn idrac_chat_action_close_chat_active_ext_removes() {
    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    // Perform ChatAction::Close.
    session_perform_action(&mut session, ChatAction::Close, ready_to_process, &mut out).unwrap();

    // Check whether ChatActive extension was removed.
    let ext = session.ctx.extensions.get::<ChatActive>();
    assert_eq!(ext, None);
}

#[test]
fn idrac_power_operation_action_client_sends_power_operation_message() {
    let test_power_option = PowerOption::ON_SYSTEM;

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    // Perform PowerOperationAction.
    session_perform_action(
        &mut session,
        PowerOperationAction {
            option: test_power_option,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Check whether client sends PowerOperation message.
    assert_encoded_expected_message(
        IDracClientMessage::PowerOperation(PowerOperation {
            power_option: test_power_option,
        }),
        &mut out,
    );
}

#[test]
fn idrac_boot_operation_action_client_sends_boot_operation_message() {
    let test_boot_option = BootOption::NORMAL;

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    // Perform BootOperationAction.
    session_perform_action(
        &mut session,
        BootOperationAction {
            option: test_boot_option,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Check whether client sends BootOperation message.
    assert_encoded_expected_message(
        IDracClientMessage::BootOperation(BootOperation {
            boot_option: test_boot_option,
        }),
        &mut out,
    );
}

#[test]
fn idrac_vflash_boot_action_client_sends_vflash_boot_message() {
    let test_vflash_id = String::from("id");

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    // Perform VFlashBootAction.
    session_perform_action(
        &mut session,
        VFlashBootAction {
            id: test_vflash_id.clone(),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Check whether client sends VFlashBoot message.
    assert_encoded_expected_message(
        IDracClientMessage::VFlashBoot(VFlashBoot {
            id: VncStr::from(test_vflash_id),
        }),
        &mut out,
    );
}

#[test]
fn idrac_update_statistics_action_client_sends_update_statistics_message() {
    let test_state = true;

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    // Perform UpdateStatisticsAction.
    session_perform_action(
        &mut session,
        UpdateStatisticsAction { state: test_state },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Check whether client sends UpdateStatistics message.
    assert_encoded_expected_message(
        IDracClientMessage::UpdateStatistics(UpdateStatistics { state: test_state }),
        &mut out,
    );
}

#[test]
fn idrac_key_action_client_sends_key_event_message() {
    const IDRAC_LED_STATUS: u8 = 128;

    let test_keysym = 1;
    let test_key_is_down = true;

    let (mut session, ready_to_process) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    // Perform KeyAction.
    session_perform_action(
        &mut session,
        KeyAction {
            is_down: test_key_is_down,
            key: Keysym::new(test_keysym),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    // Check whether client sends KeyEvent message.
    assert_encoded_expected_message(
        IDracKeyEvent {
            down: test_key_is_down,
            led_status: IDRAC_LED_STATUS,
            keysym: test_keysym,
        },
        &mut out,
    );
}

#[test]
fn idrac_session_shutdown_client_sends_terminate_messages() {
    let (session, _) = session_bootstrap(DEFAULT_IDRAC_CONTEXT);
    let mut out = WriteBuf::new();

    session.shutdown(&mut out).unwrap();

    assert_encoded_expected_message(IDracClientMessage::WindowClose(WindowClose), &mut out);
    assert_encoded_expected_message(IDracClientMessage::FocusOut(FocusOut), &mut out);
}
