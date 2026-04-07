pub use file_transfer::{
    file_create_dir_request, file_download_cancel, file_download_data, file_download_failed, file_download_request,
    file_list_data, file_list_request, file_upload_cancel, file_upload_data, file_upload_failed, file_upload_request,
};
use irontightvnc_pdu::{
    FileCreateDirRequest, FileDownloadCancel, FileDownloadData, FileDownloadFailed, FileDownloadRequest, FileListData,
    FileListRequest, FileUploadCancel, FileUploadData, FileUploadFailed, FileUploadRequest, OwnedTightServerInit,
    SecuritySubtypeList, SelectCapability, TightClientMessage, TightEncoding, TightSecuritySubtype, TightServerInit,
    TightServerMessage, TightTunnelCapability, TightUnixLoginCredentials, TunnelList,
};
use ironvnc_core::{Hint, StaticHint as _};
use proptest::collection::vec;
use proptest::prelude::*;
pub use security::{
    tight_security_subtype, tight_security_subtype_list, tight_select_capability, tight_tunnel_capability,
    tight_tunnel_list, tight_unix_login_credentials,
};

use crate::rfb::{payload, unsound_pixel_format, vnc_string};

mod file_transfer;
mod security;

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(tight_server_init()).prop_map(|(_, payload)| (TightServerInit::HINT, payload)),
        payload(tight_tunnel_capability()).prop_map(|(_, payload)| (TightTunnelCapability::HINT, payload)),
        payload(tight_tunnel_list()).prop_map(|(_, payload)| (TunnelList::HINT, payload)),
        payload(tight_security_subtype()).prop_map(|(_, payload)| (TightSecuritySubtype::HINT, payload)),
        payload(tight_security_subtype_list()).prop_map(|(_, payload)| (SecuritySubtypeList::HINT, payload)),
        payload(tight_select_capability()).prop_map(|(_, payload)| (SelectCapability::HINT, payload)),
        payload(tight_unix_login_credentials()).prop_map(|(_, payload)| (TightUnixLoginCredentials::HINT, payload)),
        payload(file_list_request()).prop_map(|(_, payload)| (FileListRequest::HINT, payload)),
        payload(file_download_request()).prop_map(|(_, payload)| (FileDownloadRequest::HINT, payload)),
        payload(file_upload_request()).prop_map(|(_, payload)| (FileUploadRequest::HINT, payload)),
        payload(file_upload_data()).prop_map(|(_, payload)| (FileUploadData::HINT, payload)),
        payload(file_download_cancel()).prop_map(|(_, payload)| (FileDownloadCancel::HINT, payload)),
        payload(file_upload_failed()).prop_map(|(_, payload)| (FileUploadFailed::HINT, payload)),
        payload(file_create_dir_request()).prop_map(|(_, payload)| (FileCreateDirRequest::HINT, payload)),
        payload(file_list_data()).prop_map(|(_, payload)| (FileListData::HINT, payload)),
        payload(file_download_data()).prop_map(|(_, payload)| (FileDownloadData::HINT, payload)),
        payload(file_upload_cancel()).prop_map(|(_, payload)| (FileUploadCancel::HINT, payload)),
        payload(file_download_failed()).prop_map(|(_, payload)| (FileDownloadFailed::HINT, payload)),
    ]
    .no_shrink()
}

pub fn tight_server_message() -> impl Strategy<Value = TightServerMessage> {
    prop_oneof![
        Just(TightServerMessage::FILE_LIST_DATA),
        Just(TightServerMessage::FILE_DOWNLOAD_DATA),
        Just(TightServerMessage::FILE_UPLOAD_CANCEL),
        Just(TightServerMessage::FILE_DOWNLOAD_FAILED),
        Just(TightServerMessage::END_OF_CONTINUOUS_UPDATES),
        Just(TightServerMessage::GII_SERVER_MESSAGE),
    ]
}

pub fn tight_client_message() -> impl Strategy<Value = TightClientMessage> {
    prop_oneof![
        Just(TightClientMessage::FILE_LIST_REQUEST),
        Just(TightClientMessage::FILE_DOWNLOAD_REQUEST),
        Just(TightClientMessage::FILE_UPLOAD_REQUEST),
        Just(TightClientMessage::FILE_UPLOAD_DATA),
        Just(TightClientMessage::FILE_DOWNLOAD_CANCEL),
        Just(TightClientMessage::FILE_UPLOAD_FAILED),
        Just(TightClientMessage::FILE_CREATE_DIRECTORY_REQUEST),
        Just(TightClientMessage::ENABLE_CONTINUOUS_UPDATES),
        Just(TightClientMessage::VIDEO_RECTANGLE_SELECTION),
        Just(TightClientMessage::GII_CLIENT_MESSAGE),
    ]
}

pub fn tight_encoding() -> impl Strategy<Value = TightEncoding> {
    prop_oneof![
        Just(TightEncoding::RAW),
        Just(TightEncoding::COPYRECT),
        Just(TightEncoding::RRE),
        Just(TightEncoding::CORRE),
        Just(TightEncoding::HEXTILE),
        Just(TightEncoding::ZLIB),
        Just(TightEncoding::TIGHT),
        Just(TightEncoding::ZLIBHEX),
        Just(TightEncoding::JPEG_QUALITY_LEVEL),
        Just(TightEncoding::DESKTOP_SIZE),
        Just(TightEncoding::LASTRECT),
        Just(TightEncoding::POINTER_POSITION),
        Just(TightEncoding::CURSOR),
        Just(TightEncoding::X_CURSOR),
        Just(TightEncoding::COMPRESSION_LEVEL),
        Just(TightEncoding::GII),
        Just(TightEncoding::JPEG_FINE_GRAINED_QUALITY_LEVEL),
        Just(TightEncoding::JPEG_SUBSAMPLING_LEVEL),
    ]
}

pub fn tight_server_init() -> impl Strategy<Value = OwnedTightServerInit> {
    (
        (1..u16::MAX).no_shrink(),
        (1..u16::MAX).no_shrink(),
        unsound_pixel_format(),
        vnc_string(),
        vec(tight_server_message(), 0..10usize),
        vec(tight_client_message(), 0..20usize),
        vec(tight_encoding(), 0..20usize),
    )
        .prop_map(
            |(
                framebuffer_width,
                framebuffer_height,
                pixel_format,
                name,
                server_messages,
                client_messages,
                encodings,
            )| {
                TightServerInit {
                    framebuffer_width,
                    framebuffer_height,
                    pixel_format,
                    name,
                    server_messages,
                    client_messages,
                    encodings,
                }
            },
        )
}
