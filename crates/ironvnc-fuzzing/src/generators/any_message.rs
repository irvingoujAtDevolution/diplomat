use arbitrary::Arbitrary;
use ironard_avc_pdu::{
    AggregationPacket, ArdAvc, ArdAvcSettingsResponse, DecodingOrder, FragmentationNalu, HevcHeader,
    VcMediaControlInfoFaceTimeVideo,
};
use ironard_pdu::{
    ArdAutoFrameUpdate, ArdAutoPasteboard, ArdClientEncryption, ArdClientInit, ArdClipboardData, ArdClipboardFlavor,
    ArdClipboardItem, ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdEncryptedInputEvent,
    ArdEncryptedMessage, ArdEncryptedMessageBody, ArdKeyEvent, ArdLookupEvent, ArdMagnifyEvent, ArdPageSwipeEvent,
    ArdPointerEvent, ArdRequestClipboard, ArdRotationEvent, ArdScrollWheelEvent, ArdSendClipboard,
    ArdServerClipboardResponse, ArdServerDragEvent, ArdServerEncryption, ArdServerInit, ArdSetDisplay,
    ArdSetServerScaling, ArdStateChange, ArdViewerInfo,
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
use ironultravnc_pdu::file_transfer::{UltraFileTransfer, UltraFileTransferHeaderResponse};
use ironultravnc_pdu::mslogon2::{MsLogon2DhChallenge, MsLogon2Response};
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptIdentCredentials, VeNCryptPlainCredentials, VeNCryptProtocolVersion,
    VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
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

macro_rules! wrapper {
    (pub enum $name:ident $( < $lt:lifetime > )? ; with $( $msg_ty:ident $( < $variant_lt:lifetime > )?, )+) => {
        #[derive(Arbitrary, Debug, PartialEq)]
        pub enum $name $( < $lt > )? {
            $( $msg_ty ( $msg_ty $( < $variant_lt > )? ) ),+
        }

        impl $( < $lt > )? $name $( < $lt > )? {
            pub fn encode_cursor(&self, cursor: &mut ironvnc_core::WriteCursor<'_>) -> Result<&'static str, ironvnc_core::Error> {
                use ironvnc_core::{StaticName as _, Encode as _};

                let name = match self {
                    $(
                        Self::$msg_ty(message) => {
                            message.encode_cursor(cursor)?;
                            $msg_ty::NAME
                        }
                    )+
                };

                Ok(name)
            }

            pub fn frame_length(&self) -> usize {
                use ironvnc_core::Encode as _;

                match self {
                    $(
                        Self::$msg_ty(message) => message.frame_length(),
                    )+
                }
            }

            pub fn decode(name: &str, src: & $( $lt )? [u8]) -> Result<Self, ironvnc_core::Error> {
                use ironvnc_core::{StaticName as _, Decode as _};

                match name {
                    $(
                        _ if name == $msg_ty::NAME => $msg_ty::decode(src).map(Self::$msg_ty),
                    )+
                    _ => panic!("unexpected case"),
                }
            }

            pub fn find_frame_length(name: &str, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
                use ironvnc_core::{StaticName as _, FindLength as _};

                match name {
                    $(
                        _ if name == $msg_ty::NAME => $msg_ty::find_frame_length(bytes),
                    )+
                    _ => panic!("unexpected case"),
                }
            }
        }
    };
}

wrapper! {
    pub enum AnyMessage<'a>;
    with
        ProtocolVersion,
        SecurityListV37<'a>,
        SecurityChoiceV37,
        SecurityChoiceV33<'a>,
        SecurityResultV38<'a>,
        SecurityResultV33,
        Rfc6143ClientInit,
        Rfc6143ServerInit<'a>,
        TightServerInit<'a>,
        VncAuthenticationChallenge,
        VncAuthenticationResponse,
        DhChallenge<'a>,
        MsLogon2DhChallenge,
        MsLogon2Response,
        ClientCutText<'a>,
        ClientCutTextExtended<'a>,
        SetPixelFormat,
        SetEncodings,
        FramebufferUpdateRequest,
        KeyEvent,
        PointerEvent,
        SetColorMapEntries,
        Bell,
        ServerCutText<'a>,
        ServerCutTextExtended<'a>,
        ArdAutoFrameUpdate,
        ArdSetDisplay,
        ArdScrollWheelEvent,
        ArdSetServerScaling,
        ArdDisplayInfo,
        ArdDisplayInfo2,
        ArdCursorImageAlpha<'a>,
        ArdCursorPosition,
        ArdServerDragEvent<'a>,
        PublicKeyExchange<'a>,
        ChallengeExchange<'a>,
        HashExchange,
        CredentialsSubtype,
        RsaAesMessage<'a>,
        VeNCryptProtocolVersion,
        VeNCryptAcknowledgment,
        VeNCryptSecuritySubtype,
        VeNCryptSecuritySubtypeList,
        VeNCryptPlainCredentials<'a>,
        VeNCryptIdentCredentials<'a>,
        TightTunnelCapability,
        TunnelList,
        TightSecuritySubtype,
        SecuritySubtypeList,
        SelectCapability,
        TightUnixLoginCredentials<'a>,
        FileListRequest<'a>,
        FileDownloadRequest<'a>,
        FileUploadRequest<'a>,
        FileUploadData<'a>,
        FileDownloadCancel<'a>,
        FileUploadFailed<'a>,
        FileCreateDirRequest<'a>,
        FileListData<'a>,
        FileDownloadData<'a>,
        FileUploadCancel<'a>,
        FileDownloadFailed<'a>,
        Screen,
        ExtendedDesktopSize,
        SetDesktopSize,
        DesktopSize,
        EnableContinuousUpdates,
        EndOfContinuousUpdates,
        Fence<'a>,
        CopyRect,
        DesktopName<'a>,
        LastRect,
        ArdEncryptedInputEvent,
        ArdKeyEvent,
        ArdPointerEvent,
        UltraAuthRepeat,
        UltraFileTransfer<'a>,
        UltraFileTransferHeaderResponse,
        // We can't fuzz the two below because, we can't implement Decode and FindLength traits for them.
        // Drives,
        // FileData<'a>,
        UltraChatMessage<'a>,
        ArdSendClipboard<'a>,
        ArdClipboardFlavor<'a>,
        ArdClipboardItem<'a>,
        ArdClipboardData<'a>,
        ArdServerClipboardResponse<'a>,
        ArdRequestClipboard,
        ArdViewerInfo,
        ArdStateChange<'a>,
        ArdAutoPasteboard,
        ArdClientEncryption,
        ArdServerEncryption,
        ArdEncryptedMessage<'a>,
        ArdEncryptedMessageBody<'a>,
        ArdClientInit,
        ArdServerInit<'a>,
        ArdAvc<'a>,
        ArdAvcSettingsResponse<'a>,
        ArdMagnifyEvent,
        ArdRotationEvent,
        ArdPageSwipeEvent,
        ArdLookupEvent,
        VcMediaControlInfoFaceTimeVideo,
        HevcHeader,
        DecodingOrder,
        FragmentationNalu,
        AggregationPacket<'a>,
        VmrcServerMessage<'a>,
        VmrcClientMessage,
        VmrcCacheUpdate<'a>,
        VmrcStampUpdate,
        VmrcKeyRepeatInfo,
        VmrcCursorPosition,
        VmrcLedState,
        IDracServerMessage,
        IDracClientMessage<'a>,
        IDracKey2Message,
        IDracKeyEvent,
}
