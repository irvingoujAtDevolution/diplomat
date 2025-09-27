use irontightvnc_pdu::{
    FileCreateDirRequest, FileDownloadCancel, FileDownloadData, FileDownloadFailed, FileDownloadRequest, FileListData,
    FileListRequest, FileUploadCancel, FileUploadData, FileUploadFailed, FileUploadRequest, SecuritySubtypeList,
    SelectCapability, TightFileTransferHint, TightPduHint, TightSecuritySubtype, TightServerInit,
    TightServerInitPduHint, TightTunnelCapability, TightUnixLoginCredentials, TightUnixLoginCredentialsHint,
    TunnelList,
};
use ironvnc_testsuite_core::{assert_decode_encode_round_trip_property, encode_decode_round_trip_tests, tight};
use proptest::prelude::*;

encode_decode_round_trip_tests! {
    generator_module: tight,
    tight_server_init;
    tight_tunnel_capability;
    tight_tunnel_list;
    tight_security_subtype;
    tight_security_subtype_list;
    tight_select_capability;
    tight_unix_login_credentials;
    file_list_request;
    file_download_request;
    file_upload_request;
    file_upload_data;
    file_download_cancel;
    file_upload_failed;
    file_create_dir_request;
    file_list_data;
    file_download_data;
    file_upload_cancel;
    file_download_failed;
}

#[test]
fn decode_encode_round_trip() {
    proptest!(|((hint, payload) in tight::any_payload())| {
        if ironvnc_core::hint_is::<TightServerInitPduHint>(hint) {
            assert_decode_encode_round_trip_property::<TightServerInit<'_>>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<TightPduHint>(hint) {
            match hint {
                TightPduHint::TunnelCapability => assert_decode_encode_round_trip_property::<TightTunnelCapability>(&payload),
                TightPduHint::TunnelList => assert_decode_encode_round_trip_property::<TunnelList>(&payload),
                TightPduHint::SecuritySubtype => assert_decode_encode_round_trip_property::<TightSecuritySubtype>(&payload),
                TightPduHint::SecuritySubtypeList => assert_decode_encode_round_trip_property::<SecuritySubtypeList>(&payload),
                TightPduHint::SelectCapability => assert_decode_encode_round_trip_property::<SelectCapability>(&payload),
            }
        } else if ironvnc_core::hint_is::<TightUnixLoginCredentialsHint>(hint) {
            assert_decode_encode_round_trip_property::<TightUnixLoginCredentials<'_>>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<TightFileTransferHint>(hint) {
            match hint {
                TightFileTransferHint::FileListRequest => assert_decode_encode_round_trip_property::<FileListRequest<'_>>(&payload),
                TightFileTransferHint::FileDownloadRequest => assert_decode_encode_round_trip_property::<FileDownloadRequest<'_>>(&payload),
                TightFileTransferHint::FileUploadRequest => assert_decode_encode_round_trip_property::<FileUploadRequest<'_>>(&payload),
                TightFileTransferHint::FileUploadData => assert_decode_encode_round_trip_property::<FileUploadData<'_>>(&payload),
                TightFileTransferHint::FileDownloadCancel => assert_decode_encode_round_trip_property::<FileDownloadCancel<'_>>(&payload),
                TightFileTransferHint::FileUploadFailed => assert_decode_encode_round_trip_property::<FileUploadFailed<'_>>(&payload),
                TightFileTransferHint::FileCreateDirRequest => assert_decode_encode_round_trip_property::<FileCreateDirRequest<'_>>(&payload),
                TightFileTransferHint::FileListData => assert_decode_encode_round_trip_property::<FileListData<'_>>(&payload),
                TightFileTransferHint::FileDownloadData => assert_decode_encode_round_trip_property::<FileDownloadData<'_>>(&payload),
                TightFileTransferHint::FileUploadCancel => assert_decode_encode_round_trip_property::<FileUploadCancel<'_>>(&payload),
                TightFileTransferHint::FileDownloadFailed => assert_decode_encode_round_trip_property::<FileDownloadFailed<'_>>(&payload),
            }
        }
        else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
