use std::time::{SystemTime, UNIX_EPOCH};

use irontightvnc_impl::TightFileTransferCtx;
use irontightvnc_pdu::{
    FileData, FileDownloadCancel, FileDownloadData, FileDownloadFailed, FileDownloadRequest, ModTime,
};
use ironvnc_core::{VncSlice, VncStr, WriteBuf};
use ironvnc_file_transfer::WinPathBuf;
use ironvnc_file_transfer::action::{FileDownloadAction, FileTransferAbortAction, FileTransferSessionEndAction};
use ironvnc_session::{FileTransferEvent, FileTransferKind, SessionEvent};
use ironvnc_testsuite_extra::mock::{FailingFileSystemAPIProvider, InMemoryFileSystemProvider, InMemoryStorage};
use ironvnc_testsuite_extra::random_data;
use rstest::rstest;

use crate::tight_file_transfer::{
    FILE_DATA_CHUNK_SIZE, FILE_TRANSFER_SUPPORTED, assert_encoded_expected_message, session_bootstrap,
    session_input_message, session_perform_action,
};

struct FileDownloadTestCase {
    file_data: Vec<FileDownloadData<'static>>,
    file_size: usize,
    expected_payload: WriteBuf,
}

fn file_download_data_mod_time() -> FileDownloadData<'static> {
    let time_now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let time_now = u32::try_from(time_now).expect("failed to cast `time_now` from u64 to u32");

    FileDownloadData::new(0, FileData::ModTime(ModTime(time_now))).unwrap()
}

fn download_empty_file() -> FileDownloadTestCase {
    FileDownloadTestCase {
        file_data: vec![file_download_data_mod_time()],
        file_size: 0,
        expected_payload: WriteBuf::new(),
    }
}

fn download_small_file() -> FileDownloadTestCase {
    let mut expected_payload = WriteBuf::new();
    expected_payload.write_slice(&random_data(FILE_DATA_CHUNK_SIZE / 2));

    FileDownloadTestCase {
        file_data: vec![
            FileDownloadData::new(
                0,
                FileData::FileContent(VncSlice::from(expected_payload.filled().to_vec())),
            )
            .unwrap(),
            file_download_data_mod_time(),
        ],
        file_size: expected_payload.filled().len(),
        expected_payload,
    }
}

fn download_big_file() -> FileDownloadTestCase {
    let mut expected_payload = WriteBuf::new();
    expected_payload.write_slice(&random_data(FILE_DATA_CHUNK_SIZE * 2 + FILE_DATA_CHUNK_SIZE / 2));

    let mut file_data = Vec::new();
    for chunk in expected_payload.filled().chunks(FILE_DATA_CHUNK_SIZE) {
        file_data.push(FileDownloadData::new(0, FileData::FileContent(VncSlice::from(chunk.to_vec()))).unwrap());
    }
    file_data.push(file_download_data_mod_time());

    FileDownloadTestCase {
        file_data,
        file_size: expected_payload.filled().len(),
        expected_payload,
    }
}

#[rstest]
#[case::download_empty_file(download_empty_file())]
#[case::download_small_file(download_small_file())]
#[case::download_big_file(download_big_file())]
fn file_download(#[case] case: FileDownloadTestCase) {
    use core::any::Any;

    let FileDownloadTestCase {
        file_data,
        file_size,
        expected_payload,
    } = case;

    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\test.txt";
    let normalized_path = VncStr::from(r"/C:\Users\user\test.txt");

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            file_size: u64::try_from(file_size).expect("usize-to-u64"),
            // Not used in TightVNC.
            compression: false,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileDownloadRequest::new(0, 0, normalized_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    for (i, msg) in file_data.iter().enumerate() {
        // If all the file data has been received, verify that it was saved correctly.
        if matches!(msg.file_data(), FileData::ModTime(_)) && i != 0 {
            let storage = session
                .ctx()
                .extensions
                .get::<TightFileTransferCtx>()
                .unwrap()
                .storage()
                .unwrap();
            let storage: &dyn Any = storage.as_ref();
            let storage = storage.downcast_ref::<InMemoryStorage>().unwrap();
            assert_eq!(expected_payload.filled(), storage.filled());
        }

        (ready_to_process, session_events) =
            session_input_message(&mut session, msg.clone(), ready_to_process, &mut out).unwrap();

        let mut event_idx = 0;
        if i == 0 {
            assert_eq!(
                SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
                    file_name: String::from("test.txt"),
                    size: file_size,
                    kind: FileTransferKind::Download,
                }),
                session_events[event_idx]
            );
            event_idx += 1;
        }

        let expected_event = match msg.file_data() {
            FileData::FileContent(file_data) => {
                SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk { size: file_data.len() })
            }
            FileData::ModTime(_) => SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
        };

        assert_eq!(expected_event, session_events[event_idx]);
    }
}

#[test]
fn file_download_ends_after_abort_action() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\test.txt";
    let normalized_path = VncStr::from(r"/C:\Users\user\test.txt");
    let file_size = FILE_DATA_CHUNK_SIZE * 3;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            file_size: u64::try_from(file_size).expect("usize-to-u64"),
            // Not used in TightVNC.
            compression: false,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileDownloadRequest::new(0, 0, normalized_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = FileDownloadData::new(
        0,
        FileData::FileContent(VncSlice::from(random_data(FILE_DATA_CHUNK_SIZE))),
    )
    .unwrap();

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();
    assert_eq!(
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: String::from("test.txt"),
            size: file_size,
            kind: FileTransferKind::Download,
        }),
        session_events[0]
    );
    assert_eq!(
        SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk {
            size: FILE_DATA_CHUNK_SIZE,
        }),
        session_events[1]
    );

    (_, session_events) =
        session_perform_action(&mut session, FileTransferAbortAction, ready_to_process, &mut out).unwrap();

    {
        let expected_message = FileDownloadCancel {
            reason: VncStr::from("User canceled file transfer"),
        };
        assert_encoded_expected_message(expected_message, &mut out);

        assert_eq!(
            SessionEvent::FileTransfer(FileTransferEvent::FileTransferFinished),
            session_events[0]
        );
    }

    let file_transfer_ctx = session.ctx().extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}

#[test]
fn file_download_ends_after_server_sent_fail() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\test.txt";
    let normalized_path = VncStr::from(r"/C:\Users\user\test.txt");
    let file_size = FILE_DATA_CHUNK_SIZE * 3;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            file_size: u64::try_from(file_size).expect("usize-to-u64"),
            // Not used in TightVNC.
            compression: false,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileDownloadRequest::new(0, 0, normalized_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = FileDownloadFailed {
        reason: VncStr::from("Download error"),
    };

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let file_transfer_ctx = session.ctx().extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}

#[test]
fn file_download_ends_after_session_end_action() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let mut session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\test.txt";
    let normalized_path = VncStr::from(r"/C:\Users\user\test.txt");
    let file_size = FILE_DATA_CHUNK_SIZE * 3;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            file_size: u64::try_from(file_size).expect("usize-to-u64"),
            // Not used in TightVNC.
            compression: false,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileDownloadRequest::new(0, 0, normalized_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = FileDownloadData::new(
        0,
        FileData::FileContent(VncSlice::from(random_data(FILE_DATA_CHUNK_SIZE))),
    )
    .unwrap();

    (ready_to_process, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();
    assert_eq!(
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted {
            file_name: String::from("test.txt"),
            size: file_size,
            kind: FileTransferKind::Download,
        }),
        session_events[0]
    );
    assert_eq!(
        SessionEvent::FileTransfer(FileTransferEvent::TransferredChunk {
            size: FILE_DATA_CHUNK_SIZE,
        }),
        session_events[1]
    );

    (_, session_events) =
        session_perform_action(&mut session, FileTransferSessionEndAction, ready_to_process, &mut out).unwrap();

    {
        let expected_message = FileDownloadCancel {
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

#[test]
fn file_download_ends_if_client_fails_to_create_storage() {
    let (mut session, mut ready_to_process) = session_bootstrap(FILE_TRANSFER_SUPPORTED, FailingFileSystemAPIProvider);
    let session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\test.txt";
    let normalized_path = VncStr::from(r"/C:\Users\user\test.txt");
    let file_size = FILE_DATA_CHUNK_SIZE * 3;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            file_size: u64::try_from(file_size).expect("usize-to-u64"),
            // Not used in TightVNC.
            compression: false,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileDownloadRequest::new(0, 0, normalized_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = FileDownloadData::new(
        0,
        FileData::FileContent(VncSlice::from(random_data(FILE_DATA_CHUNK_SIZE))),
    )
    .unwrap();

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        let expected_message = FileDownloadCancel {
            reason: VncStr::from("failed to create test.txt"),
        };
        assert_encoded_expected_message(expected_message, &mut out);
    }

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let file_transfer_ctx = session.ctx().extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}

#[test]
fn file_download_ends_if_client_fails_to_handle_file_data() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let session_events;
    let mut out = WriteBuf::new();

    let path = r"C:\Users\user\test.txt";
    let normalized_path = VncStr::from(r"/C:\Users\user\test.txt");
    let file_size = FILE_DATA_CHUNK_SIZE * 3;

    (ready_to_process, _) = session_perform_action(
        &mut session,
        FileDownloadAction {
            path: WinPathBuf::from(path),
            file_size: u64::try_from(file_size).expect("usize-to-u64"),
            // Not used in TightVNC.
            compression: false,
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileDownloadRequest::new(0, 0, normalized_path).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = file_download_data_mod_time();

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        let expected_message = FileDownloadCancel {
            reason: VncStr::from("server sent ModTime message, but there must be more file content"),
        };
        assert_encoded_expected_message(expected_message, &mut out);
    }

    assert!(matches!(
        session_events[0],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferStarted { .. })
    ));
    assert!(matches!(
        session_events[1],
        SessionEvent::FileTransfer(FileTransferEvent::FileTransferFailed { .. })
    ));

    let file_transfer_ctx = session.ctx().extensions.get::<TightFileTransferCtx>().unwrap();
    assert!(!file_transfer_ctx.is_active_file_transfer());
}
