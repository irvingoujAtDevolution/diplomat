use ironultravnc_pdu::file_transfer::{
    Abort, DirectoryContentRequest, DirectoryPacket, Drive, DriveType, Drives, FileAcceptHeader,
    FileAcceptHeaderStatus, FileChecksums, FileData, FileHeader, FilePacket, FileStatus, FileTransferRequest,
    LocationRequest, OwnedFileAcceptHeader, OwnedFileChecksums, OwnedFileHeader, OwnedFilePacket,
    OwnedUltraFileTransfer, SystemTime, UltraFileTransfer,
};
use ironvnc_core::VncString;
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
        file_checksums().prop_map(UltraFileTransfer::FileChecksums),
        Just(UltraFileTransfer::SessionStart),
        Just(UltraFileTransfer::SessionEnd),
    ]
}

pub fn abort() -> impl Strategy<Value = Abort> {
    (proptest::num::u32::ANY, proptest::num::u16::ANY).prop_map(|(permission, version)| Abort { permission, version })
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
        file_data().prop_map(DirectoryPacket::FileAttributes),
        vnc_string().prop_map(DirectoryPacket::DirectoryName),
        drives().prop_map(DirectoryPacket::DrivesResponse),
        Just(DirectoryPacket::DirectoryEnd),
    ]
}

fn file_data() -> impl Strategy<Value = FileData<'static>> {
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

fn drives() -> impl Strategy<Value = Drives> {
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

fn file_header() -> impl Strategy<Value = OwnedFileHeader> {
    (filename(), prop_oneof![file_status_opened(), Just(FileStatus::Failed),])
        .prop_map(|(name, status)| FileHeader { name, status })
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
    (
        prop::num::u16::ANY,
        prop::num::u16::ANY,
        prop::num::u16::ANY,
        prop::num::u16::ANY,
        prop::num::u16::ANY,
        prop::num::u16::ANY,
        prop::num::u16::ANY,
        prop::num::u16::ANY,
    )
        .prop_map(
            |(year, month, day_of_week, day, hour, minute, second, milliseconds)| SystemTime {
                year,
                month,
                day_of_week,
                day,
                hour,
                minute,
                second,
                milliseconds,
            },
        )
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
        .prop_map(|(file_name, status)| FileAcceptHeader { file_name, status })
}
