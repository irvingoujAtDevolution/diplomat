use ironard_pdu::{
    ArdAutoFrameUpdate, ArdAutoPasteboard, ArdClipboardData, ArdClipboardFlavor, ArdClipboardItem, ArdCursorImageAlpha,
    ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdEncryptedInputEvent, ArdKeyEvent, ArdPointerEvent,
    ArdScrollWheelEvent, ArdSendClipboard, ArdServerClipboardResponse, ArdServerDragEvent, ArdSetDisplay,
    ArdSetServerScaling, ArdStateChange, ArdViewerInfo,
};
use ironrealvnc_pdu::rsa_aes::{ChallengeExchange, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage};
use irontightvnc_pdu::{
    FileCreateDirRequest, FileDownloadCancel, FileDownloadData, FileDownloadFailed, FileDownloadRequest, FileListData,
    FileListRequest, FileUploadCancel, FileUploadData, FileUploadFailed, FileUploadRequest, SecuritySubtypeList,
    SelectCapability, TightSecuritySubtype, TightServerInit, TightTunnelCapability, TightUnixLoginCredentials,
    TunnelList,
};
use ironultravnc_pdu::chat::UltraChatMessage;
use ironultravnc_pdu::file_transfer::{Drives, FileData, UltraFileTransfer, UltraFileTransferHeaderResponse};
use ironultravnc_pdu::mslogon2::{MsLogon2DhChallenge, MsLogon2Response};
use ironultravnc_pdu::UltraAuthRepeat;
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptPlainCredentials, VeNCryptProtocolVersion, VeNCryptSecuritySubtype,
    VeNCryptSecuritySubtypeList,
};
use ironvnc_core::{Decode, FindLength, ReadCursor, StaticName};
use ironvnc_idrac_pdu::client_messages::{IDracClientMessage, IDracKey2Message, IDracKeyEvent};
use ironvnc_idrac_pdu::server_messages::IDracServerMessage;
use ironvnc_rfbext_pdu::client::ClientCutTextExtended;
use ironvnc_rfbext_pdu::continuous_updates::{EnableContinuousUpdates, EndOfContinuousUpdates};
use ironvnc_rfbext_pdu::copy_rect::CopyRect;
use ironvnc_rfbext_pdu::desktop_name::DesktopName;
use ironvnc_rfbext_pdu::fence::Fence;
use ironvnc_rfbext_pdu::last_rect::LastRect;
use ironvnc_rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize, Screen, SetDesktopSize};
use ironvnc_rfbext_pdu::server::ServerCutTextExtended;
use ironvnc_rfc6143_pdu::client::{
    ClientCutText, FramebufferUpdateRequest, KeyEvent, PointerEvent, SetEncodings, SetPixelFormat,
};
use ironvnc_rfc6143_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, Rfc6143ServerInit};
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge, VncAuthenticationResponse};
use ironvnc_rfc6143_pdu::server::{Bell, ServerCutText, SetColorMapEntries};
use ironvnc_vmware_pdu::client_messages::VmrcClientMessage;
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCursorPosition, VmrcKeyRepeatInfo, VmrcLedState, VmrcServerMessage, VmrcStampUpdate,
};

pub fn oracle(data: &[u8]) {
    decode::<ProtocolVersion>(data);
    decode::<SecurityListV37>(data);
    decode::<SecurityChoiceV37>(data);
    decode::<SecurityChoiceV33>(data);
    decode::<SecurityResultV38>(data);
    decode::<SecurityResultV33>(data);
    decode::<ClientInit>(data);
    decode::<Rfc6143ServerInit>(data);
    decode::<TightServerInit>(data);
    decode::<VncAuthenticationChallenge>(data);
    decode::<VncAuthenticationResponse>(data);
    decode::<DhChallenge>(data);
    decode::<MsLogon2DhChallenge>(data);
    decode::<MsLogon2Response>(data);
    decode::<SetPixelFormat>(data);
    decode::<SetEncodings>(data);
    decode::<FramebufferUpdateRequest>(data);
    decode::<KeyEvent>(data);
    decode::<PointerEvent>(data);
    decode::<ClientCutText>(data);
    decode::<ClientCutTextExtended>(data);
    decode::<SetColorMapEntries>(data);
    decode::<Bell>(data);
    decode::<ServerCutText>(data);
    decode::<ServerCutTextExtended>(data);
    decode::<ArdAutoFrameUpdate>(data);
    decode::<ArdSetDisplay>(data);
    decode::<ArdScrollWheelEvent>(data);
    decode::<ArdSetServerScaling>(data);
    decode::<ArdDisplayInfo>(data);
    decode::<ArdDisplayInfo2>(data);
    decode::<ArdCursorImageAlpha>(data);
    decode::<ArdCursorPosition>(data);
    decode::<ArdServerDragEvent>(data);
    decode::<PublicKeyExchange>(data);
    decode::<ChallengeExchange>(data);
    decode::<HashExchange>(data);
    decode::<CredentialsSubtype>(data);
    decode::<RsaAesMessage>(data);
    decode::<VeNCryptProtocolVersion>(data);
    decode::<VeNCryptAcknowledgment>(data);
    decode::<VeNCryptSecuritySubtype>(data);
    decode::<VeNCryptSecuritySubtypeList>(data);
    decode::<VeNCryptPlainCredentials>(data);
    decode::<TightTunnelCapability>(data);
    decode::<TunnelList>(data);
    decode::<TightSecuritySubtype>(data);
    decode::<SecuritySubtypeList>(data);
    decode::<SelectCapability>(data);
    decode::<TightUnixLoginCredentials>(data);
    decode::<FileListRequest>(data);
    decode::<FileDownloadRequest>(data);
    decode::<FileUploadRequest>(data);
    decode::<FileUploadData>(data);
    decode::<FileDownloadCancel>(data);
    decode::<FileUploadFailed>(data);
    decode::<FileCreateDirRequest>(data);
    decode::<FileListData>(data);
    decode::<FileDownloadData>(data);
    decode::<FileUploadCancel>(data);
    decode::<FileDownloadFailed>(data);
    decode::<Screen>(data);
    decode::<ExtendedDesktopSize>(data);
    decode::<SetDesktopSize>(data);
    decode::<DesktopSize>(data);
    decode::<EnableContinuousUpdates>(data);
    decode::<EndOfContinuousUpdates>(data);
    decode::<Fence>(data);
    decode::<CopyRect>(data);
    decode::<DesktopName>(data);
    decode::<LastRect>(data);
    decode::<ArdEncryptedInputEvent>(data);
    decode::<ArdKeyEvent>(data);
    decode::<ArdPointerEvent>(data);
    decode::<UltraAuthRepeat>(data);
    decode::<UltraFileTransfer>(data);
    decode::<UltraFileTransferHeaderResponse>(data);
    let _ = Drives::decode(data);
    let _ = FileData::decode(data);
    decode::<UltraChatMessage>(data);
    decode::<ArdSendClipboard>(data);
    decode::<ArdClipboardFlavor>(data);
    decode::<ArdClipboardItem>(data);
    decode::<ArdClipboardData>(data);
    decode::<ArdServerClipboardResponse>(data);
    decode::<ArdViewerInfo>(data);
    decode::<ArdStateChange>(data);
    decode::<ArdAutoPasteboard>(data);
    decode::<VmrcServerMessage>(data);
    decode::<VmrcClientMessage>(data);
    decode::<VmrcCacheUpdate>(data);
    decode::<VmrcStampUpdate>(data);
    decode::<VmrcKeyRepeatInfo>(data);
    decode::<VmrcCursorPosition>(data);
    decode::<VmrcLedState>(data);
    decode::<IDracServerMessage>(data);
    decode::<IDracClientMessage>(data);
    decode::<IDracKey2Message>(data);
    decode::<IDracKeyEvent>(data);
}

fn decode<'de, M>(src: &'de [u8])
where
    M: core::fmt::Debug + Decode<'de> + FindLength + StaticName + PartialEq,
{
    let frame_length_res = M::find_frame_length(src);

    let mut cursor = ReadCursor::new(src);

    let cursor_len_before = cursor.len();
    let decoded_msg_res = M::decode_cursor(&mut cursor);
    let cursor_len_after = cursor.len();

    match (decoded_msg_res, frame_length_res) {
        (Ok(_), Ok(Some(frame_length))) => {
            assert_eq!(
                cursor_len_before - cursor_len_after,
                frame_length,
                "Message name: {}",
                M::NAME
            );
        }
        (Ok(_), Ok(None)) | (Ok(_), Err(_)) => panic!(
            "was able to decode a {} message but not to find the frame length",
            M::NAME
        ),
        _ => {}
    }
}
