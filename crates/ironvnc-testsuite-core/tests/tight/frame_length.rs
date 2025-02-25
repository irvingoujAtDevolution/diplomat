use irontightvnc_pdu::{
    FileCreateDirRequest, FileDownloadCancel, FileDownloadData, FileDownloadFailed, FileDownloadRequest, FileListData,
    FileListRequest, FileUploadCancel, FileUploadData, FileUploadFailed, FileUploadRequest, SecuritySubtypeList,
    SelectCapability, TightFileTransferHint, TightPduHint, TightSecuritySubtype, TightServerInit,
    TightServerInitPduHint, TightTunnelCapability, TightUnixLoginCredentials, TightUnixLoginCredentialsHint,
    TunnelList,
};
use ironvnc_testsuite_core::{assert_consumed_equal_frame_length_property, frame_length_tests, tight};
use proptest::prelude::*;

frame_length_tests! {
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
fn consume_as_much_as_advertised() {
    proptest!(|((hint, payload) in tight::any_payload())| {
        if ironvnc_core::hint_is::<TightServerInitPduHint>(hint) {
            assert_consumed_equal_frame_length_property::<TightServerInit>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<TightPduHint>(hint) {
            match hint {
                TightPduHint::TunnelCapability => assert_consumed_equal_frame_length_property::<TightTunnelCapability>(&payload),
                TightPduHint::TunnelList => assert_consumed_equal_frame_length_property::<TunnelList>(&payload),
                TightPduHint::SecuritySubtype => assert_consumed_equal_frame_length_property::<TightSecuritySubtype>(&payload),
                TightPduHint::SecuritySubtypeList => assert_consumed_equal_frame_length_property::<SecuritySubtypeList>(&payload),
                TightPduHint::SelectCapability => assert_consumed_equal_frame_length_property::<SelectCapability>(&payload),
            }
        } else if ironvnc_core::hint_is::<TightUnixLoginCredentialsHint>(hint) {
            assert_consumed_equal_frame_length_property::<TightUnixLoginCredentials>(&payload)
        } else if let Some(hint) = ironvnc_core::hint_downcast::<TightFileTransferHint>(hint) {
            match hint {
                TightFileTransferHint::FileListRequest => assert_consumed_equal_frame_length_property::<FileListRequest>(&payload),
                TightFileTransferHint::FileDownloadRequest => assert_consumed_equal_frame_length_property::<FileDownloadRequest>(&payload),
                TightFileTransferHint::FileUploadRequest => assert_consumed_equal_frame_length_property::<FileUploadRequest>(&payload),
                TightFileTransferHint::FileUploadData => assert_consumed_equal_frame_length_property::<FileUploadData>(&payload),
                TightFileTransferHint::FileDownloadCancel => assert_consumed_equal_frame_length_property::<FileDownloadCancel>(&payload),
                TightFileTransferHint::FileUploadFailed => assert_consumed_equal_frame_length_property::<FileUploadFailed>(&payload),
                TightFileTransferHint::FileCreateDirRequest => assert_consumed_equal_frame_length_property::<FileCreateDirRequest>(&payload),
                TightFileTransferHint::FileListData => assert_consumed_equal_frame_length_property::<FileListData>(&payload),
                TightFileTransferHint::FileDownloadData => assert_consumed_equal_frame_length_property::<FileDownloadData>(&payload),
                TightFileTransferHint::FileUploadCancel => assert_consumed_equal_frame_length_property::<FileUploadCancel>(&payload),
                TightFileTransferHint::FileDownloadFailed => assert_consumed_equal_frame_length_property::<FileDownloadFailed>(&payload),
            }
        }
        else {
            panic!("Unexpected PDU hint type: {hint:?}");
        }
    })
}
