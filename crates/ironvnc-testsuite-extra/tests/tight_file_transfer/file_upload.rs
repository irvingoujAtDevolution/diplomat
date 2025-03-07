use irontightvnc_impl::TightFileTransferCtx;
use irontightvnc_pdu::{FileData, FileUploadCancel, FileUploadData, FileUploadFailed, FileUploadRequest, ModTime};
use ironvnc_core::{Decode, VncStr, WriteBuf};
use ironvnc_file_transfer::WinPathBuf;
use ironvnc_file_transfer::action::{
    FileTransferAbortAction, FileTransferSendNextChunkAction, FileTransferSessionEndAction, FileTransferUploadAction,
};
use ironvnc_session::{FileTransferEvent, FileTransferKind, ReadyToProcess, Session, SessionEvent, SessionResult};
use ironvnc_testsuite_extra::HOST_PATH;
use ironvnc_testsuite_extra::mock::{
    FailingFileSystemAPIProvider, FailingStorage, FileSystemProviderWithFailingStorage, InMemoryFileSystemProvider,
    InMemoryStorage, MockZipArchiver,
};
use rstest::rstest;

use crate::tight_file_transfer::{
    FILE_DATA_CHUNK_SIZE, FILE_TRANSFER_SUPPORTED, assert_encoded_expected_message, session_bootstrap,
    session_input_message, session_perform_action,
};
use crate::ultra_file_transfer::random_data;

struct FileUploadTestCase {
    file_payload: WriteBuf,
}

fn upload_empty_file() -> FileUploadTestCase {
    FileUploadTestCase {
        file_payload: WriteBuf::new(),
    }
}

fn upload_small_file() -> FileUploadTestCase {
    FileUploadTestCase {
        file_payload: {
            let mut payload = WriteBuf::new();
            payload.write_slice(&random_data(FILE_DATA_CHUNK_SIZE / 2));
            payload
        },
    }
}

fn upload_big_file() -> FileUploadTestCase {
    FileUploadTestCase {
        file_payload: {
            let mut payload = WriteBuf::new();
            payload.write_slice(&random_data(FILE_DATA_CHUNK_SIZE * 3 + FILE_DATA_CHUNK_SIZE / 2));
            payload
        },
    }
}

#[rstest]
#[case::upload_empty_file(upload_empty_file())]
#[case::upload_small_file(upload_small_file())]
#[case::upload_big_file(upload_big_file())]
fn file_upload(#[case] case: FileUploadTestCase) {
    let FileUploadTestCase { file_payload } = case;

    let payload_size = file_payload.filled_len();

    let (mut session, mut ready_to_process) = session_bootstrap(
        FILE_TRANSFER_SUPPORTED,
        InMemoryFileSystemProvider {
            storage: InMemoryStorage::new(file_payload.clone()),
        },
    );
    let session_events;
    let mut out = WriteBuf::new();

    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop";
    let normalized_full_path = VncStr::from(r"/C:\Users\user\Desktop\test");

    (ready_to_process, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            // Not used in TightVNC.
            compression: false,
            // Not used in TightVNC.
            zip_archiver: Box::new(MockZipArchiver::default()),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileUploadRequest::new(0, 0, normalized_full_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
                file_name: String::from(file_name),
                size: payload_size,
                kind: FileTransferKind::Upload
            }),
            session_events[0]
        );
    }

    process_file_chunks(file_payload.filled(), &mut session, ready_to_process).unwrap();
}

fn process_file_chunks(
    mut expected: &[u8],
    session: &mut Session,
    mut ready_to_process: ReadyToProcess,
) -> SessionResult<ReadyToProcess> {
    let mut session_events;
    let mut out = WriteBuf::new();

    while !expected.is_empty() {
        (ready_to_process, session_events) =
            session_perform_action(session, FileTransferSendNextChunkAction, ready_to_process, &mut out)?;

        let expected_len = std::cmp::min(expected.len(), FILE_DATA_CHUNK_SIZE);

        let decoded = FileUploadData::decode(out.filled())?;
        match decoded.file_data() {
            FileData::FileContent(payload) => {
                assert_eq!(&expected[..expected_len], payload.as_bytes());
            }
            FileData::ModTime(_) => panic!("Expect only FileData::FileContent"),
        }

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk { size: expected_len }),
            session_events[0]
        );

        expected = &expected[expected_len..];

        out.clear();
    }

    (ready_to_process, session_events) =
        session_perform_action(session, FileTransferSendNextChunkAction, ready_to_process, &mut out)?;

    {
        let expected_message = FileUploadData::new(0, FileData::ModTime(ModTime(0)))?;
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0]
        );
    }

    Ok(ready_to_process)
}

#[test]
fn file_upload_ends_after_abort_action() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop";
    let normalized_full_path = VncStr::from(r"/C:\Users\user\Desktop\test");

    (ready_to_process, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            // Not used in TightVNC.
            compression: false,
            // Not used in TightVNC.
            zip_archiver: Box::new(MockZipArchiver::default()),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileUploadRequest::new(0, 0, normalized_full_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
                file_name: String::from(file_name),
                size: 0,
                kind: FileTransferKind::Upload
            }),
            session_events[0]
        );
    }

    (_, session_events) =
        session_perform_action(&mut session, FileTransferAbortAction, ready_to_process, &mut out).unwrap();

    let expected_message = FileUploadFailed {
        reason: VncStr::from("User canceled file transfer"),
    };
    assert_encoded_expected_message(expected_message, &mut out);

    assert_eq!(
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
        session_events[0]
    );

    let file_transfer_ctx = session.ctx.extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}

#[test]
fn file_upload_ends_if_client_fails_to_open_storage() {
    let (mut session, ready_to_process) = session_bootstrap(FILE_TRANSFER_SUPPORTED, FailingFileSystemAPIProvider);
    let session_events;
    let mut out = WriteBuf::new();

    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop";

    (_, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            // Not used in TightVNC.
            compression: false,
            // Not used in TightVNC.
            zip_archiver: Box::new(MockZipArchiver::default()),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let file_transfer_ctx = session.ctx.extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}

#[test]
fn file_upload_ends_if_client_fails_to_send_next_chunk() {
    let file_size = 1024;

    let (mut session, mut ready_to_process) = session_bootstrap(
        FILE_TRANSFER_SUPPORTED,
        FileSystemProviderWithFailingStorage {
            storage: FailingStorage { size: file_size },
        },
    );
    let mut session_events;
    let mut out = WriteBuf::new();

    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop";
    let normalized_full_path = VncStr::from(r"/C:\Users\user\Desktop\test");

    (ready_to_process, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            // Not used in TightVNC.
            compression: false,
            // Not used in TightVNC.
            zip_archiver: Box::new(MockZipArchiver::default()),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileUploadRequest::new(0, 0, normalized_full_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
                file_name: String::from(file_name),
                size: file_size,
                kind: FileTransferKind::Upload
            }),
            session_events[0]
        );
    }

    (_, session_events) = session_perform_action(
        &mut session,
        FileTransferSendNextChunkAction,
        ready_to_process,
        &mut out,
    )
    .unwrap();

    let expected_message = FileUploadFailed {
        reason: VncStr::from("failed to read"),
    };
    assert_encoded_expected_message(expected_message, &mut out);

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let file_transfer_ctx = session.ctx.extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}

#[test]
fn file_upload_ends_after_server_sent_cancel() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop";
    let normalized_full_path = VncStr::from(r"/C:\Users\user\Desktop\test");

    (ready_to_process, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            // Not used in TightVNC.
            compression: false,
            // Not used in TightVNC.
            zip_archiver: Box::new(MockZipArchiver::default()),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileUploadRequest::new(0, 0, normalized_full_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
                file_name: String::from(file_name),
                size: 0,
                kind: FileTransferKind::Upload
            }),
            session_events[0]
        );
    }

    let message = FileUploadCancel {
        reason: VncStr::from("Failed to create file"),
    };

    (_, session_events) = session_input_message(&mut session, message, ready_to_process, &mut out).unwrap();

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let file_transfer_ctx = session.ctx.extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}

#[test]
fn file_upload_ends_after_session_end_action() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let file_name = "test";
    let path = format!("{HOST_PATH}{file_name}");
    let dst_path = r"C:\Users\user\Desktop";
    let normalized_full_path = VncStr::from(r"/C:\Users\user\Desktop\test");

    (ready_to_process, session_events) = session_perform_action(
        &mut session,
        FileTransferUploadAction {
            path: WinPathBuf::from(path),
            dst_path: WinPathBuf::from(dst_path),
            // Not used in TightVNC.
            compression: false,
            // Not used in TightVNC.
            zip_archiver: Box::new(MockZipArchiver::default()),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileUploadRequest::new(0, 0, normalized_full_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
                file_name: String::from(file_name),
                size: 0,
                kind: FileTransferKind::Upload
            }),
            session_events[0]
        );
    }

    (_, session_events) =
        session_perform_action(&mut session, FileTransferSessionEndAction, ready_to_process, &mut out).unwrap();

    {
        let expected_message = FileUploadFailed {
            reason: VncStr::from("User canceled file transfer"),
        };
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0]
        );
        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::SessionEnded),
            session_events[1]
        );
    }
}
