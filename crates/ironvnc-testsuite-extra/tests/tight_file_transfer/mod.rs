mod file_download;
mod file_list;
mod file_upload;

use core::fmt::Debug;

use irontightvnc_impl::{TightFileTransferCtx, TightPreset, TightServerSupportedMessages};
use irontightvnc_pdu::{TightClientMessage, TightServerInit, TightServerMessage};
use ironvnc_core::{DecodeOwned, PixelFormat, WellDefinedPdu, WriteBuf};
use ironvnc_file_transfer::FileSystemProvider;
use ironvnc_file_transfer::action::FileTransferSessionOpenAction;
use ironvnc_session::{
    FileTransferEvent, PixelLayout, ReadyToProcess, Session, SessionAction, SessionEvent, SessionResult,
};
use ironvnc_testsuite_extra::mock::MockZipArchiver;

const FILE_DATA_CHUNK_SIZE: usize = 8192;

const FILE_TRANSFER_SUPPORTED: TightServerSupportedMessages = TightServerSupportedMessages {
    file_list_request: true,
    file_download_request: true,
    file_upload_request: true,
    file_upload_data: true,
    file_download_cancel: true,
    file_upload_failed: true,
    file_create_dir_request: false, // TightVNC Server doesn't send FILE_CREATE_DIR_REQUEST message
    file_list_data: true,
    file_download_data: true,
    file_upload_cancel: true,
    file_download_failed: true,
};

fn session_bootstrap(
    supported_messages: TightServerSupportedMessages,
    fs_provider: impl FileSystemProvider + 'static,
) -> (Session, ReadyToProcess) {
    let mut server_messages = vec![];
    let mut client_messages = vec![];

    if supported_messages.file_list_request {
        client_messages.push(TightClientMessage::FILE_LIST_REQUEST);
    }
    if supported_messages.file_download_request {
        client_messages.push(TightClientMessage::FILE_DOWNLOAD_REQUEST);
    }
    if supported_messages.file_upload_request {
        client_messages.push(TightClientMessage::FILE_UPLOAD_REQUEST);
    }
    if supported_messages.file_upload_data {
        client_messages.push(TightClientMessage::FILE_UPLOAD_DATA);
    }
    if supported_messages.file_download_cancel {
        client_messages.push(TightClientMessage::FILE_DOWNLOAD_CANCEL);
    }
    if supported_messages.file_upload_failed {
        client_messages.push(TightClientMessage::FILE_UPLOAD_FAILED);
    }
    if supported_messages.file_create_dir_request {
        client_messages.push(TightClientMessage::FILE_CREATE_DIRECTORY_REQUEST);
    }
    if supported_messages.file_list_data {
        server_messages.push(TightServerMessage::FILE_LIST_DATA);
    }
    if supported_messages.file_download_data {
        server_messages.push(TightServerMessage::FILE_DOWNLOAD_DATA);
    }
    if supported_messages.file_upload_cancel {
        server_messages.push(TightServerMessage::FILE_UPLOAD_CANCEL);
    }
    if supported_messages.file_download_failed {
        server_messages.push(TightServerMessage::FILE_DOWNLOAD_FAILED);
    }

    let (mut session, must_poll) = Session::builder(
        Box::new(TightServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
            pixel_format: PixelFormat::RGB888LE,
            name: "".into(),
            server_messages,
            client_messages,
            encodings: vec![],
        }),
        PixelLayout::Rgba,
    )
    .with_preset(TightPreset { supported_messages })
    .build()
    .unwrap();

    let mut ready_to_process = session.poll_end(must_poll);
    let session_events;
    let mut out = WriteBuf::new();

    (ready_to_process, session_events) = session_perform_action(
        &mut session,
        FileTransferSessionOpenAction {
            fs_provider: Box::new(fs_provider),
            zip_archiver: Box::new(MockZipArchiver::default()),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert!(session.ctx().extensions.get::<TightFileTransferCtx>().is_some());
    assert_eq!(
        SessionEvent::FileTransfer(FileTransferEvent::SessionOpened),
        session_events[0]
    );

    (session, ready_to_process)
}

fn session_perform_action(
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
