use ironultravnc_pdu::file_transfer::{
    Abort, CommandResponseStatus, CommandType, DirectoryContentRequest, DirectoryPacket, DirectoryParam, Drive,
    DriveType, Drives, FileAcceptHeader, FileAcceptHeaderStatus, FileChecksums, FileData, FileHeader, FilePacket,
    FileStatus, FileTransferAccess, FileTransferRequest, LocationRequest, OwnedCommandRequest, OwnedCommandResponse,
    OwnedFileAcceptHeader, OwnedFileChecksums, OwnedFileHeader, OwnedFilePacket, OwnedUltraFileTransfer, SystemTime,
    UltraFileTransfer, UltraFileTransferVersion, RENAME_COMMAND_PATHS_SEPARATOR,
};
use ironvnc_core::{Encode, VncSlice, VncString};
use proptest::arbitrary::any;
use proptest::collection::vec;
use proptest::prelude::{prop, Just, Strategy};
use proptest::prop_oneof;

use crate::rfb::vnc_string;

pub fn ultra_file_transfer() -> impl Strategy<Value = OwnedUltraFileTransfer> {
    prop_oneof![
        content_request().prop_map(UltraFileTransfer::DirectoryContentRequest),
        file_packet().prop_map(UltraFileTransfer::FilePacket),
        file_transfer_request().prop_map(UltraFileTransfer::FileTransferRequest),
        file_header().prop_map(UltraFileTransfer::FileHeader),
        directory_packet().prop_map(UltraFileTransfer::DirectoryPacket),
        Just(UltraFileTransfer::Eof),
        abort().prop_map(UltraFileTransfer::Abort),
        file_header().prop_map(UltraFileTransfer::FileTransferOffer),
        file_accept_header().prop_map(UltraFileTransfer::FileAcceptHeader),
        command_request().prop_map(UltraFileTransfer::CommandRequest),
        command_response().prop_map(UltraFileTransfer::CommandResponse),
        file_checksums().prop_map(UltraFileTransfer::FileChecksums),
        file_transfer_access().prop_map(UltraFileTransfer::FileTransferAccess),
        Just(UltraFileTransfer::SessionStart),
        Just(UltraFileTransfer::SessionEnd),
    ]
}

pub fn abort() -> impl Strategy<Value = Abort> {
    (proptest::num::u32::ANY, proptest::num::u8::ANY).prop_map(|(permission, version)| Abort {
        permission,
        version: UltraFileTransferVersion(version),
    })
}

fn content_request() -> impl Strategy<Value = DirectoryContentRequest<'static>> {
    prop_oneof![
        Just(LocationRequest::DrivesList),
        vnc_string().prop_map(LocationRequest::DirectoryContent)
    ]
    .prop_map(DirectoryContentRequest)
}

fn directory_packet() -> impl Strategy<Value = DirectoryPacket<'static>> {
    prop_oneof![
        vnc_string().prop_map(|str| (str.into_bytes(), DirectoryParam::DirectoryName)),
        file_data().prop_map(|file_data| (
            file_data.encode_vec().expect("message payload"),
            DirectoryParam::FileAttributes
        )),
        drives().prop_map(|drives| (
            drives.encode_vec().expect("message payload"),
            DirectoryParam::DrivesResponse
        )),
        Just((Vec::new(), DirectoryParam::DirectoryEnd))
    ]
    .prop_map(|(data, directory_param)| DirectoryPacket {
        data: VncSlice::from(data),
        directory_param,
    })
}

pub fn file_data() -> impl Strategy<Value = FileData<'static>> {
    (
        prop::num::u32::ANY,
        prop::num::u64::ANY,
        prop::num::u64::ANY,
        prop::num::u64::ANY,
        prop::num::u64::ANY,
        vnc_string(),
    )
        .prop_map(
            |(attributes, creation_time, access_time, write_time, size, name)| FileData {
                attributes,
                creation_time,
                access_time,
                write_time,
                size,
                name,
            },
        )
}

pub fn drives() -> impl Strategy<Value = Drives> {
    (0..5usize).prop_flat_map(|count| vec(drive(), count).prop_map(Drives))
}

fn drive() -> impl Strategy<Value = Drive> {
    (
        prop::char::range('A', 'z'),
        prop_oneof![
            Just(DriveType::Fixed),
            Just(DriveType::Removable),
            Just(DriveType::CdRom),
            Just(DriveType::Remote),
        ],
    )
        .prop_map(|(letter, drive_type)| Drive { letter, drive_type })
}

fn file_transfer_request() -> impl Strategy<Value = FileTransferRequest<'static>> {
    (prop::bool::ANY, vnc_string()).prop_map(|(compression, path)| FileTransferRequest { compression, path })
}

fn file_checksums() -> impl Strategy<Value = OwnedFileChecksums> {
    (0..5usize).prop_flat_map(|count| vec(prop::num::u32::ANY, count).prop_map_into().prop_map(FileChecksums))
}

fn file_transfer_access() -> impl Strategy<Value = FileTransferAccess> {
    prop::bool::ANY.prop_map(|allowed| FileTransferAccess { allowed })
}

fn file_header() -> impl Strategy<Value = OwnedFileHeader> {
    (filename(), prop_oneof![file_status_opened(), Just(FileStatus::Failed),])
        .prop_map(|(path, status)| FileHeader { path, status })
}

fn filename() -> impl Strategy<Value = VncString> {
    vec(prop::char::range('A', 'z').prop_map(|char| char as u8), 0..128)
        .prop_map_into()
        .no_shrink()
}

fn file_status_opened() -> impl Strategy<Value = FileStatus> {
    (
        prop::num::u64::ANY,
        prop_oneof![system_time().prop_map(Some), Just(None),],
    )
        .prop_map(|(size, timestamp)| FileStatus::Opened { size, timestamp })
}

fn system_time() -> impl Strategy<Value = SystemTime> {
    (1601..9999u16, 1..=12u8, 1..=31u8, 0..=23u8, 0..=59u8).prop_map(|(year, month, day, hour, minute)| SystemTime {
        year,
        month,
        day,
        hour,
        minute,
    })
}

fn file_packet() -> impl Strategy<Value = OwnedFilePacket> {
    prop_oneof![
        (0..5usize).prop_flat_map(|count| vec(prop::num::u8::ANY, count)
            .prop_map_into()
            .prop_map(FilePacket::Plain)),
        (0..5usize).prop_flat_map(|count| vec(prop::num::u8::ANY, count)
            .prop_map_into()
            .prop_map(FilePacket::Compressed)),
        prop::num::u32::ANY.prop_map(FilePacket::Delta),
    ]
}

fn file_accept_header() -> impl Strategy<Value = OwnedFileAcceptHeader> {
    (
        filename(),
        prop_oneof![
            Just(FileAcceptHeaderStatus::Failed),
            Just(FileAcceptHeaderStatus::Successful)
        ],
    )
        .prop_map(|(path, status)| FileAcceptHeader { path, status })
}

pub fn rename_command_path() -> impl Strategy<Value = VncString> {
    vec(
        any::<u8>().prop_filter(
            "* is not allowed to be output string as it will be interpreted as the current and new path separator",
            |byte| *byte != RENAME_COMMAND_PATHS_SEPARATOR,
        ),
        0..128,
    )
    .prop_map(VncString::from)
    .no_shrink()
}

fn command_request() -> impl Strategy<Value = OwnedCommandRequest> {
    prop_oneof![
        (Just(CommandType::CreateDirectory), vnc_string()),
        (Just(CommandType::DeleteFile), vnc_string()),
        (
            rename_command_path().prop_map(|new_path| CommandType::Rename { new_path }),
            rename_command_path()
        ),
    ]
    .prop_map(|(ty, item)| OwnedCommandRequest::new(ty, item).expect("item doesn't contain the rename separator"))
}

fn command_response() -> impl Strategy<Value = OwnedCommandResponse> {
    (
        prop_oneof![
            (Just(CommandType::CreateDirectory), vnc_string()),
            (Just(CommandType::DeleteFile), vnc_string()),
            (
                rename_command_path().prop_map(|new_path| CommandType::Rename { new_path }),
                rename_command_path()
            ),
        ],
        prop_oneof![
            Just(CommandResponseStatus::Failed),
            Just(CommandResponseStatus::Succeed)
        ],
    )
        .prop_map(|((ty, item), status)| {
            OwnedCommandResponse::new(ty, item, status).expect("item doesn't contain the rename separator")
        })
}
