use std::collections::{BTreeMap, BTreeSet};

use ironvnc_clipboard_types::{self, Clipboard};
use ironvnc_core::{VncSlice, VncStr, WriteBuf};
use ironvnc_rfbext_impl::CutTextActionExtended;
use ironvnc_rfbext_pdu::client::ClientCutTextExtended;
use ironvnc_rfbext_pdu::clipboard::{
    ActionsFlags, ClipboardFormat, ExtendedClipboard, FormatsFlags, OwnedRfbExtClipboard, RfbExtClipboard,
};
use ironvnc_rfbext_pdu::server::ServerCutTextExtended;
use ironvnc_rfc6143_pdu::clipboard::Rfc6143Clipboard;
use ironvnc_session::{ReadyToProcess, Session, SessionEvent, SessionResult};
use ironvnc_testsuite_extra::random_data;

use crate::common::{assert_encoded_expected_message, session_input_message, session_perform_action};
use crate::rfbext_session::rfbext_session_bootstrap;

fn session_input_server_cut_text_extended_expect_session_event_clipboard(
    session: &mut Session,
    message_clipboard: RfbExtClipboard<'_>,
    event_clipboard: Clipboard,
    ready_to_process: ReadyToProcess,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let message = ServerCutTextExtended {
        clipboard: message_clipboard,
    };

    let event = SessionEvent::Clipboard(event_clipboard);

    let mut out = WriteBuf::new();
    let (ready_to_process, session_events) = session_input_message(session, message, ready_to_process, &mut out)?;

    assert_eq!(session_events.len(), 1);
    assert_eq!(session_events[0], event);
    assert_eq!(out.filled_len(), 0);

    Ok((ready_to_process, session_events))
}

fn session_perform_on_cut_text_extended_expect_client_cut_text_extended(
    session: &mut Session,
    action_clipboard: Clipboard,
    message_clipboard: OwnedRfbExtClipboard,
    ready_to_process: ReadyToProcess,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let action = CutTextActionExtended {
        clipboard: action_clipboard,
    };

    let message = ClientCutTextExtended {
        clipboard: message_clipboard,
    };

    let mut out = WriteBuf::new();
    let (ready_to_process, session_events) = session_perform_action(session, action, ready_to_process, &mut out)?;

    assert_eq!(session_events.len(), 0);
    assert_encoded_expected_message(message, &mut out);
    assert_eq!(out.filled_len(), 0);

    Ok((ready_to_process, session_events))
}

fn session_negotiate_caps(
    session: &mut Session,
    ready_to_process: ReadyToProcess,
) -> SessionResult<(ReadyToProcess, Vec<SessionEvent>)> {
    let message = ServerCutTextExtended {
        clipboard: RfbExtClipboard::Extended(ExtendedClipboard::Capabilities {
            formats: BTreeMap::from([
                (ClipboardFormat::TEXT, 1),
                (ClipboardFormat::RTF, 1),
                (ClipboardFormat::HTML, 1),
                (ClipboardFormat::DIB, 1),
                (ClipboardFormat::FILES, 1),
            ]),
            actions: ActionsFlags::CAPS
                | ActionsFlags::REQUEST
                | ActionsFlags::PEEK
                | ActionsFlags::NOTIFY
                | ActionsFlags::PROVIDE,
        }),
    };

    let mut out = WriteBuf::new();
    let (ready_to_process, session_events) = session_input_message(session, message, ready_to_process, &mut out)?;

    Ok((ready_to_process, session_events))
}

#[test]
fn handle_rfb_ext_clipboard_rfc6143() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let text = "test clipboard contents";

    let _ = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Rfc6143(Rfc6143Clipboard { text: text.into() }),
        Clipboard::Text(text.into()),
        ready_to_process,
    )
    .expect("session should handle RfbExtClipboard::Rfc6143");
}

#[test]
fn handle_rfb_ext_clipboard_rfc6143_fails_on_non_utf8_clipboard() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let non_utf8_string = [
        0xab, 0x68, 0x74, 0x74, 0x70, 0x73, 0x3a, 0x2f, 0x2f, 0x77, 0x77, 0x77, 0x2e, 0x79, 0x6f, 0x75, 0x74, 0x75,
        0x62, 0x65, 0x2e, 0x63, 0x6f, 0x6d, 0x2f, 0x77, 0x61, 0x74, 0x63, 0x68, 0x3f, 0x76, 0x3d, 0x78, 0x76, 0x46,
        0x5a, 0x6a, 0x6f, 0x35, 0x50, 0x67, 0x47, 0x30, 0xbb, 0x0a,
    ];

    let result = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Rfc6143(Rfc6143Clipboard {
            text: VncStr::from_slice(&non_utf8_string),
        }),
        Clipboard::Text("".into()),
        ready_to_process,
    );

    let err = result.expect_err("session should return an error");
    assert_eq!(
        err.root_cause().to_string(),
        "invalid utf-8 sequence of 1 bytes from index 0"
    );
}

#[test]
fn handle_rfb_ext_clipboard_extended_capabilities_message() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let _ = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Extended(ExtendedClipboard::Capabilities {
            formats: BTreeMap::from([
                (ClipboardFormat::TEXT, 1),
                (ClipboardFormat::RTF, 1),
                (ClipboardFormat::HTML, 1),
                (ClipboardFormat::DIB, 1),
                (ClipboardFormat::FILES, 1),
            ]),
            actions: ActionsFlags::CAPS
                | ActionsFlags::REQUEST
                | ActionsFlags::PEEK
                | ActionsFlags::NOTIFY
                | ActionsFlags::PROVIDE,
        }),
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Capabilities {
            formats: BTreeMap::from([
                (ironvnc_clipboard_types::ClipboardFormat::Text, 1),
                (ironvnc_clipboard_types::ClipboardFormat::RTF, 1),
                (ironvnc_clipboard_types::ClipboardFormat::HTML, 1),
                (ironvnc_clipboard_types::ClipboardFormat::DIB, 1),
                (ironvnc_clipboard_types::ClipboardFormat::FILES, 1),
            ]),
            actions: BTreeSet::from([
                ironvnc_clipboard_types::Action::Capabilities,
                ironvnc_clipboard_types::Action::Request,
                ironvnc_clipboard_types::Action::Peek,
                ironvnc_clipboard_types::Action::Notify,
                ironvnc_clipboard_types::Action::Provide,
            ]),
        }),
        ready_to_process,
    )
    .expect("session should handle RfbExtClipboard::Extended Capabilities");
}

#[test]
fn handle_rfb_ext_clipboard_extended_request_message() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let _ = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Extended(ExtendedClipboard::Request {
            formats: FormatsFlags::TEXT | FormatsFlags::RTF | FormatsFlags::HTML | FormatsFlags::DIB,
        }),
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Request {
            formats: BTreeSet::from([
                ironvnc_clipboard_types::ClipboardFormat::Text,
                ironvnc_clipboard_types::ClipboardFormat::RTF,
                ironvnc_clipboard_types::ClipboardFormat::HTML,
                ironvnc_clipboard_types::ClipboardFormat::DIB,
            ]),
        }),
        ready_to_process,
    )
    .expect("session should handle RfbExtClipboard::Extended Request");
}

#[test]
fn handle_rfb_ext_clipboard_extended_peek_message() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let _ = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Extended(ExtendedClipboard::Peek),
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Peek),
        ready_to_process,
    )
    .expect("session should handle RfbExtClipboard::Extended Peek");
}

#[test]
fn handle_rfb_ext_clipboard_extended_notify_message() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let _ = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Extended(ExtendedClipboard::Notify {
            formats: FormatsFlags::TEXT | FormatsFlags::RTF | FormatsFlags::HTML | FormatsFlags::DIB,
        }),
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Notify {
            formats: BTreeSet::from([
                ironvnc_clipboard_types::ClipboardFormat::Text,
                ironvnc_clipboard_types::ClipboardFormat::RTF,
                ironvnc_clipboard_types::ClipboardFormat::HTML,
                ironvnc_clipboard_types::ClipboardFormat::DIB,
            ]),
        }),
        ready_to_process,
    )
    .expect("session should handle RfbExtClipboard::Extended Notify");
}

#[test]
fn handle_rfb_ext_clipboard_extended_provide_message() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let data = random_data(1024 * 4);

    let _ = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Extended(ExtendedClipboard::Provide {
            formats: FormatsFlags::TEXT | FormatsFlags::RTF | FormatsFlags::HTML | FormatsFlags::DIB,
            data: VncSlice::from(data.clone()),
        }),
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Provide {
            formats: BTreeSet::from([
                ironvnc_clipboard_types::ClipboardFormat::Text,
                ironvnc_clipboard_types::ClipboardFormat::RTF,
                ironvnc_clipboard_types::ClipboardFormat::HTML,
                ironvnc_clipboard_types::ClipboardFormat::DIB,
            ]),
            data,
        }),
        ready_to_process,
    )
    .expect("session should handle RfbExtClipboard::Extended Provide");
}

#[test]
fn handle_rfb_ext_clipboard_fails_on_unknown_format() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let result = session_input_server_cut_text_extended_expect_session_event_clipboard(
        &mut session,
        RfbExtClipboard::Extended(ExtendedClipboard::Request {
            formats: FormatsFlags::TEXT
                | FormatsFlags::RTF
                | FormatsFlags::HTML
                | FormatsFlags::DIB
                | FormatsFlags::FILES,
        }),
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Request {
            formats: BTreeSet::from([
                ironvnc_clipboard_types::ClipboardFormat::Text,
                ironvnc_clipboard_types::ClipboardFormat::RTF,
                ironvnc_clipboard_types::ClipboardFormat::HTML,
                ironvnc_clipboard_types::ClipboardFormat::DIB,
                ironvnc_clipboard_types::ClipboardFormat::FILES,
            ]),
        }),
        ready_to_process,
    );

    let err = result.expect_err("session should return an error");
    assert_eq!(
        err.root_cause().to_string(),
        "server sent unknown format value: FormatsFlags(FILES)"
    );
}

#[test]
fn handle_on_cut_text_rfc6143_action() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let text = "test clipboard contents";

    let _ = session_perform_on_cut_text_extended_expect_client_cut_text_extended(
        &mut session,
        Clipboard::Text(text.into()),
        RfbExtClipboard::Rfc6143(Rfc6143Clipboard { text: text.into() }),
        ready_to_process,
    )
    .expect("session should handle CutTextActionExtended with Clipboard::Text");
}

#[test]
fn handle_on_cut_text_extended_capabilities_action() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let (ready_to_process, _) = session_negotiate_caps(&mut session, ready_to_process)
        .expect("negotiating clipboard capabilities should succeed");

    let _ = session_perform_on_cut_text_extended_expect_client_cut_text_extended(
        &mut session,
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Capabilities {
            formats: BTreeMap::from([
                (ironvnc_clipboard_types::ClipboardFormat::Text, 1),
                (ironvnc_clipboard_types::ClipboardFormat::RTF, 1),
                (ironvnc_clipboard_types::ClipboardFormat::HTML, 1),
                (ironvnc_clipboard_types::ClipboardFormat::DIB, 1),
                (ironvnc_clipboard_types::ClipboardFormat::FILES, 1),
            ]),
            actions: BTreeSet::from([
                ironvnc_clipboard_types::Action::Capabilities,
                ironvnc_clipboard_types::Action::Request,
                ironvnc_clipboard_types::Action::Peek,
                ironvnc_clipboard_types::Action::Notify,
                ironvnc_clipboard_types::Action::Provide,
            ]),
        }),
        RfbExtClipboard::Extended(ExtendedClipboard::Capabilities {
            formats: BTreeMap::from([
                (ClipboardFormat::TEXT, 1),
                (ClipboardFormat::RTF, 1),
                (ClipboardFormat::HTML, 1),
                (ClipboardFormat::DIB, 1),
                (ClipboardFormat::FILES, 1),
            ]),
            actions: ActionsFlags::CAPS
                | ActionsFlags::REQUEST
                | ActionsFlags::PEEK
                | ActionsFlags::NOTIFY
                | ActionsFlags::PROVIDE,
        }),
        ready_to_process,
    )
    .expect("session should handle CutTextActionExtended with Clipboard::Extended Capabilities");
}

#[test]
fn handle_on_cut_text_extended_request_action() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let (ready_to_process, _) = session_negotiate_caps(&mut session, ready_to_process)
        .expect("negotiating clipboard capabilities should succeed");

    let _ = session_perform_on_cut_text_extended_expect_client_cut_text_extended(
        &mut session,
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Request {
            formats: BTreeSet::from([
                ironvnc_clipboard_types::ClipboardFormat::Text,
                ironvnc_clipboard_types::ClipboardFormat::RTF,
                ironvnc_clipboard_types::ClipboardFormat::HTML,
                ironvnc_clipboard_types::ClipboardFormat::DIB,
                ironvnc_clipboard_types::ClipboardFormat::FILES,
            ]),
        }),
        RfbExtClipboard::Extended(ExtendedClipboard::Request {
            formats: FormatsFlags::TEXT
                | FormatsFlags::RTF
                | FormatsFlags::HTML
                | FormatsFlags::DIB
                | FormatsFlags::FILES,
        }),
        ready_to_process,
    )
    .expect("session should handle CutTextActionExtended with Clipboard::Extended Request");
}

#[test]
fn handle_on_cut_text_extended_peek_action() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let (ready_to_process, _) = session_negotiate_caps(&mut session, ready_to_process)
        .expect("negotiating clipboard capabilities should succeed");

    let _ = session_perform_on_cut_text_extended_expect_client_cut_text_extended(
        &mut session,
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Peek),
        RfbExtClipboard::Extended(ExtendedClipboard::Peek),
        ready_to_process,
    )
    .expect("session should handle CutTextActionExtended with Clipboard::Extended Peek");
}

#[test]
fn handle_on_cut_text_extended_notify_action() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let (ready_to_process, _) = session_negotiate_caps(&mut session, ready_to_process)
        .expect("negotiating clipboard capabilities should succeed");

    let _ = session_perform_on_cut_text_extended_expect_client_cut_text_extended(
        &mut session,
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Notify {
            formats: BTreeSet::from([
                ironvnc_clipboard_types::ClipboardFormat::Text,
                ironvnc_clipboard_types::ClipboardFormat::RTF,
                ironvnc_clipboard_types::ClipboardFormat::HTML,
                ironvnc_clipboard_types::ClipboardFormat::DIB,
                ironvnc_clipboard_types::ClipboardFormat::FILES,
            ]),
        }),
        RfbExtClipboard::Extended(ExtendedClipboard::Notify {
            formats: FormatsFlags::TEXT
                | FormatsFlags::RTF
                | FormatsFlags::HTML
                | FormatsFlags::DIB
                | FormatsFlags::FILES,
        }),
        ready_to_process,
    )
    .expect("session should handle CutTextActionExtended with Clipboard::Extended Notify");
}

#[test]
fn handle_on_cut_text_extended_provide_action() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let (ready_to_process, _) = session_negotiate_caps(&mut session, ready_to_process)
        .expect("negotiating clipboard capabilities should succeed");

    let data = random_data(1024 * 4);

    let _ = session_perform_on_cut_text_extended_expect_client_cut_text_extended(
        &mut session,
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Provide {
            formats: BTreeSet::from([
                ironvnc_clipboard_types::ClipboardFormat::Text,
                ironvnc_clipboard_types::ClipboardFormat::RTF,
                ironvnc_clipboard_types::ClipboardFormat::HTML,
                ironvnc_clipboard_types::ClipboardFormat::DIB,
                ironvnc_clipboard_types::ClipboardFormat::FILES,
            ]),
            data: data.clone(),
        }),
        RfbExtClipboard::Extended(ExtendedClipboard::Provide {
            formats: FormatsFlags::TEXT
                | FormatsFlags::RTF
                | FormatsFlags::HTML
                | FormatsFlags::DIB
                | FormatsFlags::FILES,
            data: data.into(),
        }),
        ready_to_process,
    )
    .expect("session should handle CutTextActionExtended with Clipboard::Extended Request");
}

#[test]
fn handle_on_cut_extended_action_fails_when_extended_clipboard_is_not_negotiated() {
    let (mut session, ready_to_process) = rfbext_session_bootstrap(1, 1);

    let result = session_perform_on_cut_text_extended_expect_client_cut_text_extended(
        &mut session,
        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Peek),
        RfbExtClipboard::Extended(ExtendedClipboard::Peek),
        ready_to_process,
    );

    let err = result.expect_err("session should return an error");
    assert_eq!(err.root_cause().to_string(), "Extended clipboard is not negotiated");
}
