pub use boot_operation::BootOperation;
pub use chat::Chat;
pub use focus_out::FocusOut;
pub use heartbeat::Heartbeat;
use ironvnc_core::{
    BodyFindLength, Decode as _, DecodeBody, Encode as _, EncodeBody, Error, FindLength as _, GetHint, Hint, IntoOwned,
    ReadCursor, StaticName as _, TypeTag, WriteCursor, check_body_fixed_part_size, ensure_body_fixed_part_size,
    impl_pdu_borrowing,
};
pub use key_event::{IDracKeyEvent, IDracKeyEventHint};
pub use key2_message::{IDracKey2Message, IDracKey2MessageHint, KEY2_LENGTH, Key2};
pub use power_operation::PowerOperation;
pub use sharing_approval::SharingApproval;
pub use sharing_request::SharingRequest;
pub use update_statistics::UpdateStatistics;
pub use vflash_boot::VFlashBoot;
pub use window_close::WindowClose;

use crate::IDRAC_MESSAGE_TYPE;

mod boot_operation;
mod chat;
mod focus_out;
mod heartbeat;
mod key2_message;
mod key_event;
mod power_operation;
mod sharing_approval;
mod sharing_request;
mod update_statistics;
mod vflash_boot;
mod window_close;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IDracClientMessageId(pub u8);

impl IDracClientMessageId {
    pub const HEARTBEAT: Self = Self(246);
    pub const SHARING_REQUEST: Self = Self(244);
    pub const SHARING_APPROVAL: Self = Self(245);
    pub const POWER_OPERATION: Self = Self(241);
    pub const BOOT_OPERATION: Self = Self(240);
    pub const CHAT: Self = Self(243);
    pub const VFLASH_BOOT: Self = Self(251);
    pub const UPDATE_STATISTICS: Self = Self(247);
    pub const FOCUS_OUT: Self = Self(252);
    pub const WINDOW_CLOSE: Self = Self(249);

    // TODO: Add implementation for this messages. We don't have enough information about messages structure right now.
    // pub const QUERY_HOST_LED: Self = Self(178);
    // pub const USB_RESET_REQUEST: Self = Self(248);
    // pub const UPDATE_PIXEL_FORMAT: Self = Self(250);
}

#[derive(Debug, Clone, Copy)]
pub enum IDracClientMessageHint {
    Heartbeat,
    SharingRequest,
    SharingApproval,
    PowerOperation,
    BootOperation,
    Chat,
    VFlashBoot,
    UpdateStatistics,
    FocusOut,
    WindowClose,
}

impl Hint for IDracClientMessageHint {
    fn as_str(&self) -> &'static str {
        match self {
            IDracClientMessageHint::Heartbeat => "Heartbeat",
            IDracClientMessageHint::SharingRequest => "SharingRequest",
            IDracClientMessageHint::SharingApproval => "SharingApproval",
            IDracClientMessageHint::PowerOperation => "PowerOperation",
            IDracClientMessageHint::BootOperation => "BootOperation",
            IDracClientMessageHint::Chat => "Chat",
            IDracClientMessageHint::VFlashBoot => "VFlashBoot",
            IDracClientMessageHint::UpdateStatistics => "UpdateStatistics",
            IDracClientMessageHint::FocusOut => "FocusOut",
            IDracClientMessageHint::WindowClose => "WindowClose",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum IDracClientMessage<'a> {
    Heartbeat(Heartbeat),
    SharingRequest(SharingRequest),
    SharingApproval(SharingApproval),
    PowerOperation(PowerOperation),
    BootOperation(BootOperation),
    Chat(Chat<'a>),
    VFlashBoot(VFlashBoot<'a>),
    UpdateStatistics(UpdateStatistics),
    FocusOut(FocusOut),
    WindowClose(WindowClose),
}

impl IDracClientMessage<'_> {
    pub fn message_id(&self) -> IDracClientMessageId {
        match self {
            IDracClientMessage::Heartbeat(_) => IDracClientMessageId::HEARTBEAT,
            IDracClientMessage::SharingRequest(_) => IDracClientMessageId::SHARING_REQUEST,
            IDracClientMessage::SharingApproval(_) => IDracClientMessageId::SHARING_APPROVAL,
            IDracClientMessage::PowerOperation(_) => IDracClientMessageId::POWER_OPERATION,
            IDracClientMessage::BootOperation(_) => IDracClientMessageId::BOOT_OPERATION,
            IDracClientMessage::Chat(_) => IDracClientMessageId::CHAT,
            IDracClientMessage::VFlashBoot(_) => IDracClientMessageId::VFLASH_BOOT,
            IDracClientMessage::UpdateStatistics(_) => IDracClientMessageId::UPDATE_STATISTICS,
            IDracClientMessage::FocusOut(_) => IDracClientMessageId::FOCUS_OUT,
            IDracClientMessage::WindowClose(_) => IDracClientMessageId::WINDOW_CLOSE,
        }
    }
}

impl TypeTag for IDracClientMessage<'_> {
    const MESSAGE_TYPE: u8 = IDRAC_MESSAGE_TYPE;
}

impl GetHint for IDracClientMessage<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match self {
            IDracClientMessage::Heartbeat(_) => &IDracClientMessageHint::Heartbeat,
            IDracClientMessage::SharingRequest(_) => &IDracClientMessageHint::SharingRequest,
            IDracClientMessage::SharingApproval(_) => &IDracClientMessageHint::SharingApproval,
            IDracClientMessage::PowerOperation(_) => &IDracClientMessageHint::PowerOperation,
            IDracClientMessage::BootOperation(_) => &IDracClientMessageHint::BootOperation,
            IDracClientMessage::Chat(_) => &IDracClientMessageHint::Chat,
            IDracClientMessage::VFlashBoot(_) => &IDracClientMessageHint::VFlashBoot,
            IDracClientMessage::UpdateStatistics(_) => &IDracClientMessageHint::UpdateStatistics,
            IDracClientMessage::FocusOut(_) => &IDracClientMessageHint::FocusOut,
            IDracClientMessage::WindowClose(_) => &IDracClientMessageHint::WindowClose,
        }
    }
}

impl BodyFindLength for IDracClientMessage<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* message subtype */ + 1 /* client message id */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let message_id = IDracClientMessageId(bytes[1]);

        let find_frame_length_fn = match message_id {
            IDracClientMessageId::HEARTBEAT => Heartbeat::find_frame_length,
            IDracClientMessageId::SHARING_REQUEST => SharingRequest::find_frame_length,
            IDracClientMessageId::SHARING_APPROVAL => SharingApproval::find_frame_length,
            IDracClientMessageId::POWER_OPERATION => PowerOperation::find_frame_length,
            IDracClientMessageId::BOOT_OPERATION => BootOperation::find_frame_length,
            IDracClientMessageId::CHAT => Chat::find_frame_length,
            IDracClientMessageId::VFLASH_BOOT => VFlashBoot::find_frame_length,
            IDracClientMessageId::UPDATE_STATISTICS => UpdateStatistics::find_frame_length,
            IDracClientMessageId::FOCUS_OUT => FocusOut::find_frame_length,
            IDracClientMessageId::WINDOW_CLOSE => WindowClose::find_frame_length,
            _ => {
                return Err(Error::UnexpectedMessageType {
                    name: "message id",
                    got: message_id.0,
                });
            }
        };

        let Some(message_len) = find_frame_length_fn(&bytes[2..])? else {
            return Ok(None);
        };

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`message_len` max value is 65_537 (chat message). \
        `Self::BODY_FIXED_PART_SIZE` + 65_537 = 65_539, which can't overflow usize"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + message_len))
    }
}

impl EncodeBody for IDracClientMessage<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        dst.write_u8(0);
        dst.write_u8(self.message_id().0);

        match self {
            IDracClientMessage::Heartbeat(heartbeat) => heartbeat.encode_cursor(dst)?,
            IDracClientMessage::SharingRequest(sharing_request) => sharing_request.encode_cursor(dst)?,
            IDracClientMessage::SharingApproval(sharing_approval) => sharing_approval.encode_cursor(dst)?,
            IDracClientMessage::PowerOperation(power_operation) => power_operation.encode_cursor(dst)?,
            IDracClientMessage::BootOperation(boot_operation) => boot_operation.encode_cursor(dst)?,
            IDracClientMessage::Chat(chat) => chat.encode_cursor(dst)?,
            IDracClientMessage::VFlashBoot(vflash_boot) => vflash_boot.encode_cursor(dst)?,
            IDracClientMessage::UpdateStatistics(update_statistics) => update_statistics.encode_cursor(dst)?,
            IDracClientMessage::FocusOut(focus_out) => focus_out.encode_cursor(dst)?,
            IDracClientMessage::WindowClose(window_close) => window_close.encode_cursor(dst)?,
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let message_len = match self {
            IDracClientMessage::Heartbeat(heartbeat) => heartbeat.frame_length(),
            IDracClientMessage::SharingRequest(sharing_request) => sharing_request.frame_length(),
            IDracClientMessage::SharingApproval(sharing_approval) => sharing_approval.frame_length(),
            IDracClientMessage::PowerOperation(power_operation) => power_operation.frame_length(),
            IDracClientMessage::BootOperation(boot_operation) => boot_operation.frame_length(),
            IDracClientMessage::Chat(chat) => chat.frame_length(),
            IDracClientMessage::VFlashBoot(vflash_boot) => vflash_boot.frame_length(),
            IDracClientMessage::UpdateStatistics(update_statistics) => update_statistics.frame_length(),
            IDracClientMessage::FocusOut(focus_out) => focus_out.frame_length(),
            IDracClientMessage::WindowClose(window_close) => window_close.frame_length(),
        };

        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(message_len);
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for IDracClientMessage<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let _message_subtype = src.read_u8();
        let message_id = IDracClientMessageId(src.read_u8());

        match message_id {
            IDracClientMessageId::HEARTBEAT => Ok(IDracClientMessage::Heartbeat(Heartbeat::decode_cursor(src)?)),
            IDracClientMessageId::SHARING_REQUEST => {
                Ok(IDracClientMessage::SharingRequest(SharingRequest::decode_cursor(src)?))
            }
            IDracClientMessageId::SHARING_APPROVAL => Ok(IDracClientMessage::SharingApproval(
                SharingApproval::decode_cursor(src)?,
            )),
            IDracClientMessageId::POWER_OPERATION => {
                Ok(IDracClientMessage::PowerOperation(PowerOperation::decode_cursor(src)?))
            }
            IDracClientMessageId::BOOT_OPERATION => {
                Ok(IDracClientMessage::BootOperation(BootOperation::decode_cursor(src)?))
            }
            IDracClientMessageId::CHAT => Ok(IDracClientMessage::Chat(Chat::decode_cursor(src)?)),
            IDracClientMessageId::VFLASH_BOOT => Ok(IDracClientMessage::VFlashBoot(VFlashBoot::decode_cursor(src)?)),
            IDracClientMessageId::UPDATE_STATISTICS => Ok(IDracClientMessage::UpdateStatistics(
                UpdateStatistics::decode_cursor(src)?,
            )),
            IDracClientMessageId::FOCUS_OUT => Ok(IDracClientMessage::FocusOut(FocusOut::decode_cursor(src)?)),
            IDracClientMessageId::WINDOW_CLOSE => Ok(IDracClientMessage::WindowClose(WindowClose::decode_cursor(src)?)),
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "message id",
                reason: "unknown message id",
            }),
        }
    }
}

impl_pdu_borrowing!(IDracClientMessage, OwnedIdracClientMessage);

impl IntoOwned for IDracClientMessage<'_> {
    type Owned = OwnedIdracClientMessage;

    fn into_owned(self) -> Self::Owned {
        match self {
            IDracClientMessage::Heartbeat(heartbeat) => IDracClientMessage::Heartbeat(heartbeat),
            IDracClientMessage::SharingRequest(sharing_request) => IDracClientMessage::SharingRequest(sharing_request),
            IDracClientMessage::SharingApproval(sharing_approval) => {
                IDracClientMessage::SharingApproval(sharing_approval)
            }
            IDracClientMessage::PowerOperation(power_operation) => IDracClientMessage::PowerOperation(power_operation),
            IDracClientMessage::BootOperation(boot_operation) => IDracClientMessage::BootOperation(boot_operation),
            IDracClientMessage::Chat(chat) => IDracClientMessage::Chat(chat.into_owned()),
            IDracClientMessage::VFlashBoot(vflash_boot) => IDracClientMessage::VFlashBoot(vflash_boot.into_owned()),
            IDracClientMessage::UpdateStatistics(update_statistics) => {
                IDracClientMessage::UpdateStatistics(update_statistics)
            }
            IDracClientMessage::FocusOut(focus_out) => IDracClientMessage::FocusOut(focus_out),
            IDracClientMessage::WindowClose(window_close) => IDracClientMessage::WindowClose(window_close),
        }
    }
}
