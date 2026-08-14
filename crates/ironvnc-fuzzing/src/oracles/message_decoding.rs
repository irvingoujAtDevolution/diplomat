use ironard_avc_pdu::{
    AggregationPacket, ArdAvc, ArdAvcSettingsResponse, DecodingOrder, FragmentationNalu, HevcHeader,
    VcMediaControlInfoFaceTimeVideo,
};
use ironard_pdu::{
    ArdAutoFrameUpdate, ArdAutoPasteboard, ArdClientEncryption, ArdClientInit, ArdClipboardData, ArdClipboardFlavor,
    ArdClipboardItem, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdEncryptedInputEvent,
    ArdEncryptedMessage, ArdEncryptedMessageBody, ArdKeyEvent, ArdLookupEvent, ArdMagnifyEvent, ArdPageSwipeEvent,
    ArdPointerEvent, ArdRotationEvent, ArdScrollWheelEvent, ArdSendClipboard, ArdServerClipboardResponse,
    ArdServerDragEvent, ArdServerEncryption, ArdServerInit, ArdSetDisplay, ArdSetServerScaling, ArdStateChange,
    ArdViewerInfo,
};
use ironrealvnc_pdu::rsa_aes::{ChallengeExchange, CredentialsSubtype, HashExchange, PublicKeyExchange, RsaAesMessage};
use irontightvnc_pdu::{
    FileCreateDirRequest, FileDownloadCancel, FileDownloadData, FileDownloadFailed, FileDownloadRequest, FileListData,
    FileListRequest, FileUploadCancel, FileUploadData, FileUploadFailed, FileUploadRequest, SecuritySubtypeList,
    SelectCapability, TightSecuritySubtype, TightServerInit, TightTunnelCapability, TightUnixLoginCredentials,
    TunnelList,
};
use ironultravnc_pdu::UltraAuthRepeat;
use ironultravnc_pdu::chat::UltraChatMessage;
use ironultravnc_pdu::file_transfer::{Drives, FileData, UltraFileTransfer, UltraFileTransferHeaderResponse};
use ironultravnc_pdu::mslogon2::{MsLogon2DhChallenge, MsLogon2Response};
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptIdentCredentials, VeNCryptPlainCredentials, VeNCryptProtocolVersion,
    VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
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
use ironvnc_rfc6143_pdu::initialisation::{Rfc6143ClientInit, Rfc6143ServerInit};
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge, VncAuthenticationResponse};
use ironvnc_rfc6143_pdu::server::{Bell, ServerCutText, SetColorMapEntries};
use ironvnc_vmware_pdu::client_messages::VmrcClientMessage;
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCursorPosition, VmrcKeyRepeatInfo, VmrcLedState, VmrcServerMessage, VmrcStampUpdate,
};

pub fn oracle(data: &[u8]) {
    decode::<ProtocolVersion>(data);
    decode::<SecurityListV37<'_>>(data);
    decode::<SecurityChoiceV37>(data);
    decode::<SecurityChoiceV33<'_>>(data);
    decode::<SecurityResultV38<'_>>(data);
    decode::<SecurityResultV33>(data);
    decode::<Rfc6143ClientInit>(data);
    decode::<Rfc6143ServerInit<'_>>(data);
    decode::<TightServerInit<'_>>(data);
    decode::<VncAuthenticationChallenge>(data);
    decode::<VncAuthenticationResponse>(data);
    decode::<DhChallenge<'_>>(data);
    decode::<MsLogon2DhChallenge>(data);
    decode::<MsLogon2Response>(data);
    decode::<SetPixelFormat>(data);
    decode::<SetEncodings>(data);
    decode::<FramebufferUpdateRequest>(data);
    decode::<KeyEvent>(data);
    decode::<PointerEvent>(data);
    decode::<ClientCutText<'_>>(data);
    decode::<ClientCutTextExtended<'_>>(data);
    decode::<SetColorMapEntries>(data);
    decode::<Bell>(data);
    decode::<ServerCutText<'_>>(data);
    decode::<ServerCutTextExtended<'_>>(data);
    decode::<ArdAutoFrameUpdate>(data);
    decode::<ArdSetDisplay>(data);
    decode::<ArdScrollWheelEvent>(data);
    decode::<ArdSetServerScaling>(data);
    decode::<ArdDisplayInfo>(data);
    decode::<ArdDisplayInfo2>(data);
    decode::<ArdCursorImageAlpha<'_>>(data);
    decode::<ArdCursorPosition>(data);
    decode::<ArdServerDragEvent<'_>>(data);
    decode::<PublicKeyExchange<'_>>(data);
    decode::<ChallengeExchange<'_>>(data);
    decode::<HashExchange>(data);
    decode::<CredentialsSubtype>(data);
    decode::<RsaAesMessage<'_>>(data);
    decode::<VeNCryptProtocolVersion>(data);
    decode::<VeNCryptAcknowledgment>(data);
    decode::<VeNCryptSecuritySubtype>(data);
    decode::<VeNCryptSecuritySubtypeList>(data);
    decode::<VeNCryptPlainCredentials<'_>>(data);
    decode::<VeNCryptIdentCredentials<'_>>(data);
    decode::<TightTunnelCapability>(data);
    decode::<TunnelList>(data);
    decode::<TightSecuritySubtype>(data);
    decode::<SecuritySubtypeList>(data);
    decode::<SelectCapability>(data);
    decode::<TightUnixLoginCredentials<'_>>(data);
    decode::<FileListRequest<'_>>(data);
    decode::<FileDownloadRequest<'_>>(data);
    decode::<FileUploadRequest<'_>>(data);
    decode::<FileUploadData<'_>>(data);
    decode::<FileDownloadCancel<'_>>(data);
    decode::<FileUploadFailed<'_>>(data);
    decode::<FileCreateDirRequest<'_>>(data);
    decode::<FileListData<'_>>(data);
    decode::<FileDownloadData<'_>>(data);
    decode::<FileUploadCancel<'_>>(data);
    decode::<FileDownloadFailed<'_>>(data);
    decode::<Screen>(data);
    decode::<ExtendedDesktopSize>(data);
    decode::<SetDesktopSize>(data);
    decode::<DesktopSize>(data);
    decode::<EnableContinuousUpdates>(data);
    decode::<EndOfContinuousUpdates>(data);
    decode::<Fence<'_>>(data);
    decode::<CopyRect>(data);
    decode::<DesktopName<'_>>(data);
    decode::<LastRect>(data);
    decode::<ArdEncryptedInputEvent>(data);
    decode::<ArdKeyEvent>(data);
    decode::<ArdPointerEvent>(data);
    decode::<UltraAuthRepeat>(data);
    decode::<UltraFileTransfer<'_>>(data);
    decode::<UltraFileTransferHeaderResponse>(data);
    let _ = Drives::decode(data);
    let _ = FileData::decode(data);
    decode::<UltraChatMessage<'_>>(data);
    decode::<ArdSendClipboard<'_>>(data);
    decode::<ArdClipboardFlavor<'_>>(data);
    decode::<ArdClipboardItem<'_>>(data);
    decode::<ArdClipboardData<'_>>(data);
    decode::<ArdServerClipboardResponse<'_>>(data);
    decode::<ArdViewerInfo>(data);
    decode::<ArdStateChange<'_>>(data);
    decode::<ArdAutoPasteboard>(data);
    decode::<ArdClientEncryption>(data);
    decode::<ArdServerEncryption>(data);
    decode::<ArdEncryptedMessage<'_>>(data);
    decode::<ArdEncryptedMessageBody<'_>>(data);
    decode::<ArdClientInit>(data);
    decode::<ArdServerInit<'_>>(data);
    decode::<ArdAvc<'_>>(data);
    decode::<ArdAvcSettingsResponse<'_>>(data);
    decode::<ArdMagnifyEvent>(data);
    decode::<ArdRotationEvent>(data);
    decode::<ArdPageSwipeEvent>(data);
    decode::<ArdLookupEvent>(data);
    decode::<VcMediaControlInfoFaceTimeVideo>(data);
    decode::<HevcHeader>(data);
    decode::<DecodingOrder>(data);
    decode::<FragmentationNalu>(data);
    decode::<AggregationPacket<'_>>(data);
    decode::<VmrcServerMessage<'_>>(data);
    decode::<VmrcClientMessage>(data);
    decode::<VmrcCacheUpdate<'_>>(data);
    decode::<VmrcStampUpdate>(data);
    decode::<VmrcKeyRepeatInfo>(data);
    decode::<VmrcCursorPosition>(data);
    decode::<VmrcLedState>(data);
    decode::<IDracServerMessage>(data);
    decode::<IDracClientMessage<'_>>(data);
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
