use std::borrow::Cow;

use ironultravnc_pdu::file_transfer::{
    DirectoryContentRequest, DirectoryPacket, Drive, DriveType, Drives, FileChecksums, FileData, FileTransferRequest,
    LocationRequest, OwnedFileChecksums, OwnedUltraFileTransfer, UltraFileTransfer,
};
use proptest::collection::vec;
use proptest::prelude::{prop, Just, Strategy};
use proptest::prop_oneof;

use crate::rfb::vnc_string;

pub fn ultra_file_transfer() -> impl Strategy<Value = OwnedUltraFileTransfer> {
    prop_oneof![
        Just(UltraFileTransfer::SessionStart),
        Just(UltraFileTransfer::SessionEnd),
        abort(),
        file_checksums().prop_map(UltraFileTransfer::FileChecksums),
        content_request().prop_map(UltraFileTransfer::DirectoryContentRequest),
        directory_packet().prop_map(UltraFileTransfer::DirectoryPacket),
        file_transfer_request().prop_map(UltraFileTransfer::FileTransferRequest),
    ]
}

pub fn abort() -> impl Strategy<Value = OwnedUltraFileTransfer> {
    (proptest::num::u32::ANY, proptest::num::u16::ANY)
        .prop_map(|(permission, version)| UltraFileTransfer::Abort { permission, version })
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
    (0..5usize).prop_flat_map(|count| {
        vec(prop::num::u32::ANY, count).prop_map(|checksums| FileChecksums(Cow::Owned(checksums)))
    })
}
