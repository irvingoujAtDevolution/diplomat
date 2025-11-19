use irontightvnc_pdu::{FileCreateDirRequest, FileListData, FileListRequest, SizeData, TightFileListFlags};
use ironvnc_core::{VncStr, WriteBuf};
use ironvnc_file_transfer::action::{CreateRemoteDirectoryAction, RequestDirectoryContentAction, RequestDrivesAction};
use ironvnc_file_transfer::{OffsetDateTime, WinPathBuf};
use ironvnc_session::{ContentType, Drive, DriveType, FileTransferEvent, RemoteObject, RemoteObjectType, SessionEvent};
use ironvnc_testsuite_extra::mock::InMemoryFileSystemProvider;

use crate::tight_file_transfer::{
    FILE_TRANSFER_SUPPORTED, assert_encoded_expected_message, session_bootstrap, session_input_message,
    session_perform_action,
};

#[test]
fn file_list_request_succeeded() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let session_events;
    let mut out = WriteBuf::new();

    let requested_dirname = r"C:\test";
    let formatted_dirname = r"/C:\test";

    (ready_to_process, _) = session_perform_action(
        &mut session,
        RequestDirectoryContentAction {
            path: WinPathBuf::from(requested_dirname),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message =
            FileListRequest::new(TightFileListFlags::empty(), VncStr::from(formatted_dirname)).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let test_dir_mod_time_unix = 1730729179;
    let test_file_mod_time_unix = 1730729183;

    let msg = FileListData::new(
        TightFileListFlags::empty(),
        vec![
            SizeData {
                size: u32::MAX,
                data: test_dir_mod_time_unix,
            },
            SizeData {
                size: 1024,
                data: test_file_mod_time_unix,
            },
        ],
        vec![VncStr::from("test_dir"), VncStr::from("test_file")],
    )
    .unwrap();

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        let expected_event =
            SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(ContentType::DirectoryContent {
                path: requested_dirname.to_owned(),
                entries: vec![
                    // The client adds a `..` directory to enable navigation to the parent directory.
                    RemoteObject {
                        ty: RemoteObjectType::Directory,
                        creation_time: None,
                        access_time: None,
                        write_time: None,
                        size: None,
                        name: "..".to_owned(),
                    },
                    RemoteObject {
                        ty: RemoteObjectType::Directory,
                        creation_time: OffsetDateTime::from_unix_timestamp(i64::from(test_dir_mod_time_unix)).ok(),
                        access_time: OffsetDateTime::from_unix_timestamp(i64::from(test_dir_mod_time_unix)).ok(),
                        write_time: OffsetDateTime::from_unix_timestamp(i64::from(test_dir_mod_time_unix)).ok(),
                        size: Some(u64::from(u32::MAX)),
                        name: "test_dir".to_owned(),
                    },
                    RemoteObject {
                        ty: RemoteObjectType::File,
                        creation_time: OffsetDateTime::from_unix_timestamp(i64::from(test_file_mod_time_unix)).ok(),
                        access_time: OffsetDateTime::from_unix_timestamp(i64::from(test_file_mod_time_unix)).ok(),
                        write_time: OffsetDateTime::from_unix_timestamp(i64::from(test_file_mod_time_unix)).ok(),
                        size: Some(1024u64),
                        name: "test_file".to_owned(),
                    },
                ],
            }));

        assert_eq!(expected_event, session_events[0]);
    }
}

#[test]
fn file_list_request_failed() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let session_events;
    let mut out = WriteBuf::new();

    let requested_dirname = r"C:\test";
    let formatted_dirname = r"/C:\test";

    (ready_to_process, _) = session_perform_action(
        &mut session,
        RequestDirectoryContentAction {
            path: WinPathBuf::from(requested_dirname),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message =
            FileListRequest::new(TightFileListFlags::empty(), VncStr::from(formatted_dirname)).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = FileListData::new(TightFileListFlags::ERROR, vec![], vec![]).unwrap();

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        let expected_event =
            SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(ContentType::ContentRequestError {
                error: anyhow::Error::msg("an error occurred while examining the requested directory"),
            }));

        assert_eq!(expected_event, session_events[0]);
    }
}

#[test]
fn file_list_request_drives_succeeded() {
    let (mut session, mut ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let session_events;
    let mut out = WriteBuf::new();

    (ready_to_process, _) =
        session_perform_action(&mut session, RequestDrivesAction, ready_to_process, &mut out).unwrap();

    {
        let expected_message = FileListRequest::new(TightFileListFlags::empty(), VncStr::from("/")).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }

    let msg = FileListData::new(
        TightFileListFlags::empty(),
        vec![
            SizeData {
                size: u32::MAX,
                data: 0,
            },
            SizeData {
                size: u32::MAX,
                data: 0,
            },
        ],
        vec![VncStr::from("C:"), VncStr::from("D:")],
    )
    .unwrap();

    (_, session_events) = session_input_message(&mut session, msg, ready_to_process, &mut out).unwrap();

    {
        let expected_event =
            SessionEvent::FileTransfer(FileTransferEvent::ReceivedContent(ContentType::DrivesContent(vec![
                Drive {
                    letter: 'C',
                    drive_type: DriveType::Fixed,
                },
                Drive {
                    letter: 'D',
                    drive_type: DriveType::Fixed,
                },
            ])));

        assert_eq!(expected_event, session_events[0]);
    }
}

#[test]
fn file_create_dir_request() {
    let (mut session, ready_to_process) =
        session_bootstrap(FILE_TRANSFER_SUPPORTED, InMemoryFileSystemProvider::default());
    let mut out = WriteBuf::new();

    let requested_dirname = r"C:\test";
    let formatted_dirname = r"/C:\test";

    _ = session_perform_action(
        &mut session,
        CreateRemoteDirectoryAction {
            path: WinPathBuf::from(requested_dirname),
        },
        ready_to_process,
        &mut out,
    )
    .unwrap();

    {
        let expected_message = FileCreateDirRequest::new(VncStr::from(formatted_dirname)).unwrap();
        assert_encoded_expected_message(expected_message, &mut out);
    }
}
