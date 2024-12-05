use alloc::borrow::Cow;
use core::fmt::{Debug, Formatter};

pub use chat::Chat;
pub use client_exit::ClientExit;
pub use client_list_auth_key::{ClientListAuthKey, ConnectedClient};
pub use first_boot_device::FirstBootDevice;
pub use fps_data::FpsData;
pub use graceful_shutdown::GracefulShutdown;
pub use host_power_state::HostPowerState;
use ironvnc_core::{
    check_body_fixed_part_size, ensure_body_fixed_part_size, impl_pdu_borrowing, BodyFindLength, Decode, DecodeBody,
    Encode, EncodeBody, Error, FindLength, GetHint, Hint, IntoOwned, ReadCursor, TypeTag, WriteCursor,
};
pub use key2_request::Key2Request;
pub use keyboard_led_status::KeyboardLedStatus;
pub use new_client_joined::NewClientJoined;
pub use session_is_shared::SessionIsShared;
pub use sharing_request::SharingRequest;
pub use sharing_request_approved::SharingRequestApproved;
pub use statistics_data::StatisticsData;
pub use system_lockdown::SystemLockdown;
pub use vflash_boot_selection::VFlashBootSelection;
pub use vflash_partition_list::VFlashPartitionList;

use crate::server_messages::vflash_partition_list::VFLASH_LABEL_SIZE;
use crate::{IDRAC_MESSAGE_TYPE, IP_ADDR_LENGTH, USER_NAME_LENGTH};

mod chat;
mod client_exit;
mod client_list_auth_key;
mod first_boot_device;
mod fps_data;
mod graceful_shutdown;
mod host_power_state;
mod key2_request;
mod keyboard_led_status;
mod new_client_joined;
mod session_is_shared;
mod sharing_request;
mod sharing_request_approved;
mod statistics_data;
mod system_lockdown;
mod vflash_boot_selection;
mod vflash_partition_list;

pub type UserName = IDracString<USER_NAME_LENGTH>;
type IpAddress = IDracString<IP_ADDR_LENGTH>;
type VFlashLabel = IDracString<VFLASH_LABEL_SIZE>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct IDracString<const SIZE: usize>(pub [u8; SIZE]);

impl<const SIZE: usize> IDracString<SIZE> {
    pub fn to_str(&self) -> Cow<str> {
        String::from_utf8_lossy(&self.0[..self.0.iter().position(|&c| c == 0).unwrap_or(self.0.len())])
    }
}

impl<const SIZE: usize> Debug for IDracString<SIZE> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "iDracString({}", self.to_str())?;
        write!(f, ")")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IDracServerMessageSubType(pub u8);

impl IDracServerMessageSubType {
    pub const CLIENT_LIST_AUTH_KEY: Self = Self(172);
    pub const KEYBOARD_LED_STATUS: Self = Self(178);
    pub const HOST_POWER_STATE: Self = Self(161);
    pub const FIRST_BOOT_DEVICE: Self = Self(167);
    pub const FPS_DATA: Self = Self(171);
    pub const STATISTICS_DATA: Self = Self(170);
    pub const SHARING_REQUEST: Self = Self(165);
    pub const SHARING_REQUEST_APPROVED: Self = Self(166);
    pub const NEW_CLIENT_JOINED: Self = Self(162);
    pub const CLIENT_EXIT: Self = Self(173);
    pub const SYSTEM_LOCKDOWN: Self = Self(168);
    pub const GRACEFUL_SHUTDOWN: Self = Self(169);
    pub const CHAT: Self = Self(163);
    pub const KEY2_REQUEST_FROM_SERVER: Self = Self(179);
    pub const SESSION_IS_SHARED: Self = Self(164);
    pub const VFLASH_PARTITION_LIST: Self = Self(175);
    pub const VFLASH_BOOT_SELECTION: Self = Self(177);

    // TODO: Add implementation for this message. We don't have enough information about the message structure right now.
    // pub const DELL_MSG_FRAME_BUFFER_UPDATE: Self = Self(174);
}

#[derive(Debug, Copy, Clone)]
pub enum IDracServerMessageHint {
    ClientListAuthKey,
    KeyboardLedStatus,
    HostPowerState,
    FirstBootDevice,
    FpsData,
    StatisticsData,
    SharingRequest,
    SharingRequestApproved,
    NewClientJoined,
    ClientExit,
    SystemLockdown,
    GracefulShutdown,
    Chat,
    Key2RequestFromServer,
    SessionIsShared,
    VFlashPartitionList,
    VFlashBootSelection,
}

impl Hint for IDracServerMessageHint {
    fn as_str(&self) -> &'static str {
        match self {
            IDracServerMessageHint::ClientListAuthKey => "ClientListAuthKey",
            IDracServerMessageHint::KeyboardLedStatus => "KeyboardLedStatus",
            IDracServerMessageHint::HostPowerState => "HostPowerState",
            IDracServerMessageHint::FirstBootDevice => "FirstBootDevice",
            IDracServerMessageHint::FpsData => "FpsData",
            IDracServerMessageHint::StatisticsData => "StatisticsData",
            IDracServerMessageHint::SharingRequest => "SharingRequest",
            IDracServerMessageHint::SharingRequestApproved => "SharingRequestApproved",
            IDracServerMessageHint::NewClientJoined => "NewClientJoined",
            IDracServerMessageHint::ClientExit => "ClientExit",
            IDracServerMessageHint::SystemLockdown => "SystemLockdown",
            IDracServerMessageHint::GracefulShutdown => "GracefulShutdown",
            IDracServerMessageHint::Chat => "Chat",
            IDracServerMessageHint::Key2RequestFromServer => "Key2RequestFromServer",
            IDracServerMessageHint::SessionIsShared => "SessionIsShared",
            IDracServerMessageHint::VFlashPartitionList => "VFlashPartitionList",
            IDracServerMessageHint::VFlashBootSelection => "VFlashBootSelection",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum IDracServerMessage<'a> {
    ClientListAuthKey(ClientListAuthKey),
    KeyboardLedStatus(KeyboardLedStatus),
    HostPowerState(HostPowerState),
    FirstBootDevice(FirstBootDevice),
    FpsData(FpsData),
    StatisticsData(StatisticsData),
    SharingRequest(SharingRequest),
    SharingRequestApproved(SharingRequestApproved),
    NewClientJoined(NewClientJoined),
    ClientExit(ClientExit),
    SystemLockdown(SystemLockdown),
    GracefulShutdown(GracefulShutdown),
    Chat(Chat<'a>),
    Key2Request(Key2Request),
    SessionIsShared(SessionIsShared),
    VFlashPartitionList(VFlashPartitionList),
    VFlashBootSelection(VFlashBootSelection),
}

impl IDracServerMessage<'_> {
    pub fn message_subtype(&self) -> IDracServerMessageSubType {
        match self {
            IDracServerMessage::ClientListAuthKey(_) => IDracServerMessageSubType::CLIENT_LIST_AUTH_KEY,
            IDracServerMessage::KeyboardLedStatus(_) => IDracServerMessageSubType::KEYBOARD_LED_STATUS,
            IDracServerMessage::HostPowerState(_) => IDracServerMessageSubType::HOST_POWER_STATE,
            IDracServerMessage::FirstBootDevice(_) => IDracServerMessageSubType::FIRST_BOOT_DEVICE,
            IDracServerMessage::FpsData(_) => IDracServerMessageSubType::FPS_DATA,
            IDracServerMessage::StatisticsData(_) => IDracServerMessageSubType::STATISTICS_DATA,
            IDracServerMessage::SharingRequest(_) => IDracServerMessageSubType::SHARING_REQUEST,
            IDracServerMessage::SharingRequestApproved(_) => IDracServerMessageSubType::SHARING_REQUEST_APPROVED,
            IDracServerMessage::NewClientJoined(_) => IDracServerMessageSubType::NEW_CLIENT_JOINED,
            IDracServerMessage::ClientExit(_) => IDracServerMessageSubType::CLIENT_EXIT,
            IDracServerMessage::SystemLockdown(_) => IDracServerMessageSubType::SYSTEM_LOCKDOWN,
            IDracServerMessage::GracefulShutdown(_) => IDracServerMessageSubType::GRACEFUL_SHUTDOWN,
            IDracServerMessage::Chat(_) => IDracServerMessageSubType::CHAT,
            IDracServerMessage::Key2Request(_) => IDracServerMessageSubType::KEY2_REQUEST_FROM_SERVER,
            IDracServerMessage::SessionIsShared(_) => IDracServerMessageSubType::SESSION_IS_SHARED,
            IDracServerMessage::VFlashPartitionList(_) => IDracServerMessageSubType::VFLASH_PARTITION_LIST,
            IDracServerMessage::VFlashBootSelection(_) => IDracServerMessageSubType::VFLASH_BOOT_SELECTION,
        }
    }
}

impl TypeTag for IDracServerMessage<'_> {
    const MESSAGE_TYPE: u8 = IDRAC_MESSAGE_TYPE;
}

impl GetHint for IDracServerMessage<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match self {
            IDracServerMessage::ClientListAuthKey(_) => &IDracServerMessageHint::ClientListAuthKey,
            IDracServerMessage::KeyboardLedStatus(_) => &IDracServerMessageHint::KeyboardLedStatus,
            IDracServerMessage::HostPowerState(_) => &IDracServerMessageHint::HostPowerState,
            IDracServerMessage::FirstBootDevice(_) => &IDracServerMessageHint::FirstBootDevice,
            IDracServerMessage::FpsData(_) => &IDracServerMessageHint::FpsData,
            IDracServerMessage::StatisticsData(_) => &IDracServerMessageHint::StatisticsData,
            IDracServerMessage::SharingRequest(_) => &IDracServerMessageHint::SharingRequest,
            IDracServerMessage::SharingRequestApproved(_) => &IDracServerMessageHint::SharingRequestApproved,
            IDracServerMessage::NewClientJoined(_) => &IDracServerMessageHint::NewClientJoined,
            IDracServerMessage::ClientExit(_) => &IDracServerMessageHint::ClientExit,
            IDracServerMessage::SystemLockdown(_) => &IDracServerMessageHint::SystemLockdown,
            IDracServerMessage::GracefulShutdown(_) => &IDracServerMessageHint::GracefulShutdown,
            IDracServerMessage::Chat(_) => &IDracServerMessageHint::Chat,
            IDracServerMessage::Key2Request(_) => &IDracServerMessageHint::Key2RequestFromServer,
            IDracServerMessage::SessionIsShared(_) => &IDracServerMessageHint::SessionIsShared,
            IDracServerMessage::VFlashPartitionList(_) => &IDracServerMessageHint::VFlashPartitionList,
            IDracServerMessage::VFlashBootSelection(_) => &IDracServerMessageHint::VFlashBootSelection,
        }
    }
}

impl BodyFindLength for IDracServerMessage<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* message subtype */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let message_subtype = IDracServerMessageSubType(bytes[0]);

        let find_frame_length_fn = match message_subtype {
            IDracServerMessageSubType::CLIENT_LIST_AUTH_KEY => ClientListAuthKey::find_frame_length,
            IDracServerMessageSubType::KEYBOARD_LED_STATUS => KeyboardLedStatus::find_frame_length,
            IDracServerMessageSubType::HOST_POWER_STATE => HostPowerState::find_frame_length,
            IDracServerMessageSubType::FIRST_BOOT_DEVICE => FirstBootDevice::find_frame_length,
            IDracServerMessageSubType::FPS_DATA => FpsData::find_frame_length,
            IDracServerMessageSubType::STATISTICS_DATA => StatisticsData::find_frame_length,
            IDracServerMessageSubType::SHARING_REQUEST => SharingRequest::find_frame_length,
            IDracServerMessageSubType::SHARING_REQUEST_APPROVED => SharingRequestApproved::find_frame_length,
            IDracServerMessageSubType::NEW_CLIENT_JOINED => NewClientJoined::find_frame_length,
            IDracServerMessageSubType::CLIENT_EXIT => ClientExit::find_frame_length,
            IDracServerMessageSubType::SYSTEM_LOCKDOWN => SystemLockdown::find_frame_length,
            IDracServerMessageSubType::GRACEFUL_SHUTDOWN => GracefulShutdown::find_frame_length,
            IDracServerMessageSubType::CHAT => Chat::find_frame_length,
            IDracServerMessageSubType::KEY2_REQUEST_FROM_SERVER => Key2Request::find_frame_length,
            IDracServerMessageSubType::SESSION_IS_SHARED => SessionIsShared::find_frame_length,
            IDracServerMessageSubType::VFLASH_PARTITION_LIST => VFlashPartitionList::find_frame_length,
            IDracServerMessageSubType::VFLASH_BOOT_SELECTION => VFlashBootSelection::find_frame_length,
            _ => {
                return Err(Error::UnexpectedMessageType {
                    name: "message subtype",
                    got: message_subtype.0,
                })
            }
        };

        let Some(message_len) = find_frame_length_fn(&bytes[1..])? else {
            return Ok(None);
        };

        Ok(Some(Self::BODY_FIXED_PART_SIZE + message_len))
    }
}

impl EncodeBody for IDracServerMessage<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        dst.write_u8(self.message_subtype().0);

        match self {
            IDracServerMessage::ClientListAuthKey(client_list_auth_key) => client_list_auth_key.encode_cursor(dst)?,
            IDracServerMessage::KeyboardLedStatus(keyboard_led_status) => keyboard_led_status.encode_cursor(dst)?,
            IDracServerMessage::HostPowerState(host_power_state) => host_power_state.encode_cursor(dst)?,
            IDracServerMessage::FirstBootDevice(first_boot_device) => first_boot_device.encode_cursor(dst)?,
            IDracServerMessage::FpsData(fps_data) => fps_data.encode_cursor(dst)?,
            IDracServerMessage::StatisticsData(statistics_data) => statistics_data.encode_cursor(dst)?,
            IDracServerMessage::SharingRequest(sharing_request) => sharing_request.encode_cursor(dst)?,
            IDracServerMessage::SharingRequestApproved(sharing_request_approved) => {
                sharing_request_approved.encode_cursor(dst)?
            }
            IDracServerMessage::NewClientJoined(new_client_joined) => new_client_joined.encode_cursor(dst)?,
            IDracServerMessage::ClientExit(client_exit) => client_exit.encode_cursor(dst)?,
            IDracServerMessage::SystemLockdown(system_lockdown) => system_lockdown.encode_cursor(dst)?,
            IDracServerMessage::GracefulShutdown(graceful_shutdown) => graceful_shutdown.encode_cursor(dst)?,
            IDracServerMessage::Chat(chat) => chat.encode_cursor(dst)?,
            IDracServerMessage::Key2Request(key2_request_from_server) => key2_request_from_server.encode_cursor(dst)?,
            IDracServerMessage::SessionIsShared(session_is_shared) => session_is_shared.encode_cursor(dst)?,
            IDracServerMessage::VFlashPartitionList(vflash_partition_list) => {
                vflash_partition_list.encode_cursor(dst)?
            }
            IDracServerMessage::VFlashBootSelection(vflash_boot_selection) => {
                vflash_boot_selection.encode_cursor(dst)?
            }
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let message_len = match self {
            IDracServerMessage::ClientListAuthKey(client_list_auth_key) => client_list_auth_key.frame_length(),
            IDracServerMessage::KeyboardLedStatus(keyboard_led_status) => keyboard_led_status.frame_length(),
            IDracServerMessage::HostPowerState(host_power_state) => host_power_state.frame_length(),
            IDracServerMessage::FirstBootDevice(first_boot_device) => first_boot_device.frame_length(),
            IDracServerMessage::FpsData(fps_data) => fps_data.frame_length(),
            IDracServerMessage::StatisticsData(statistics_data) => statistics_data.frame_length(),
            IDracServerMessage::SharingRequest(sharing_request) => sharing_request.frame_length(),
            IDracServerMessage::SharingRequestApproved(sharing_request_approved) => {
                sharing_request_approved.frame_length()
            }
            IDracServerMessage::NewClientJoined(new_client_joined) => new_client_joined.frame_length(),
            IDracServerMessage::ClientExit(client_exit) => client_exit.frame_length(),
            IDracServerMessage::SystemLockdown(system_lockdown) => system_lockdown.frame_length(),
            IDracServerMessage::GracefulShutdown(graceful_shutdown) => graceful_shutdown.frame_length(),
            IDracServerMessage::Chat(chat) => chat.frame_length(),
            IDracServerMessage::Key2Request(key2_request_from_server) => key2_request_from_server.frame_length(),
            IDracServerMessage::SessionIsShared(session_is_shared) => session_is_shared.frame_length(),
            IDracServerMessage::VFlashPartitionList(vflash_partition_list) => vflash_partition_list.frame_length(),
            IDracServerMessage::VFlashBootSelection(vflash_boot_selection) => vflash_boot_selection.frame_length(),
        };

        Self::BODY_FIXED_PART_SIZE + message_len
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for IDracServerMessage<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let message_subtype = IDracServerMessageSubType(src.read_u8());

        match message_subtype {
            IDracServerMessageSubType::CLIENT_LIST_AUTH_KEY => Ok(IDracServerMessage::ClientListAuthKey(
                ClientListAuthKey::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::KEYBOARD_LED_STATUS => Ok(IDracServerMessage::KeyboardLedStatus(
                KeyboardLedStatus::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::HOST_POWER_STATE => {
                Ok(IDracServerMessage::HostPowerState(HostPowerState::decode_cursor(src)?))
            }
            IDracServerMessageSubType::FIRST_BOOT_DEVICE => Ok(IDracServerMessage::FirstBootDevice(
                FirstBootDevice::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::FPS_DATA => Ok(IDracServerMessage::FpsData(FpsData::decode_cursor(src)?)),
            IDracServerMessageSubType::STATISTICS_DATA => {
                Ok(IDracServerMessage::StatisticsData(StatisticsData::decode_cursor(src)?))
            }
            IDracServerMessageSubType::SHARING_REQUEST => {
                Ok(IDracServerMessage::SharingRequest(SharingRequest::decode_cursor(src)?))
            }
            IDracServerMessageSubType::SHARING_REQUEST_APPROVED => Ok(IDracServerMessage::SharingRequestApproved(
                SharingRequestApproved::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::NEW_CLIENT_JOINED => Ok(IDracServerMessage::NewClientJoined(
                NewClientJoined::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::CLIENT_EXIT => {
                Ok(IDracServerMessage::ClientExit(ClientExit::decode_cursor(src)?))
            }
            IDracServerMessageSubType::SYSTEM_LOCKDOWN => {
                Ok(IDracServerMessage::SystemLockdown(SystemLockdown::decode_cursor(src)?))
            }
            IDracServerMessageSubType::GRACEFUL_SHUTDOWN => Ok(IDracServerMessage::GracefulShutdown(
                GracefulShutdown::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::CHAT => Ok(IDracServerMessage::Chat(Chat::decode_cursor(src)?)),
            IDracServerMessageSubType::KEY2_REQUEST_FROM_SERVER => {
                Ok(IDracServerMessage::Key2Request(Key2Request::decode_cursor(src)?))
            }
            IDracServerMessageSubType::SESSION_IS_SHARED => Ok(IDracServerMessage::SessionIsShared(
                SessionIsShared::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::VFLASH_PARTITION_LIST => Ok(IDracServerMessage::VFlashPartitionList(
                VFlashPartitionList::decode_cursor(src)?,
            )),
            IDracServerMessageSubType::VFLASH_BOOT_SELECTION => Ok(IDracServerMessage::VFlashBootSelection(
                VFlashBootSelection::decode_cursor(src)?,
            )),
            _ => Err(Error::InvalidMessage {
                name: "IDracServerMessage",
                field: "message subtype",
                reason: "unknown message subtype",
            }),
        }
    }
}

impl_pdu_borrowing!(IDracServerMessage, OwnedIDracServerMessage);

impl IntoOwned for IDracServerMessage<'_> {
    type Owned = OwnedIDracServerMessage;

    fn into_owned(self) -> Self::Owned {
        match self {
            IDracServerMessage::ClientListAuthKey(client_list_auth_key) => {
                IDracServerMessage::ClientListAuthKey(client_list_auth_key)
            }
            IDracServerMessage::KeyboardLedStatus(keyboard_led_status) => {
                IDracServerMessage::KeyboardLedStatus(keyboard_led_status)
            }
            IDracServerMessage::HostPowerState(host_power_state) => {
                IDracServerMessage::HostPowerState(host_power_state)
            }
            IDracServerMessage::FirstBootDevice(first_boot_device) => {
                IDracServerMessage::FirstBootDevice(first_boot_device)
            }
            IDracServerMessage::FpsData(fps_data) => IDracServerMessage::FpsData(fps_data),
            IDracServerMessage::StatisticsData(statistics_data) => IDracServerMessage::StatisticsData(statistics_data),
            IDracServerMessage::SharingRequest(sharing_request) => IDracServerMessage::SharingRequest(sharing_request),
            IDracServerMessage::SharingRequestApproved(sharing_request_approved) => {
                IDracServerMessage::SharingRequestApproved(sharing_request_approved)
            }
            IDracServerMessage::NewClientJoined(new_client_joined) => {
                IDracServerMessage::NewClientJoined(new_client_joined)
            }
            IDracServerMessage::ClientExit(client_exit) => IDracServerMessage::ClientExit(client_exit),
            IDracServerMessage::SystemLockdown(system_lockdown) => IDracServerMessage::SystemLockdown(system_lockdown),
            IDracServerMessage::GracefulShutdown(graceful_shutdown) => {
                IDracServerMessage::GracefulShutdown(graceful_shutdown)
            }
            IDracServerMessage::Chat(chat) => IDracServerMessage::Chat(chat.into_owned()),
            IDracServerMessage::Key2Request(key2_request_from_server) => {
                IDracServerMessage::Key2Request(key2_request_from_server)
            }
            IDracServerMessage::SessionIsShared(session_is_shared) => {
                IDracServerMessage::SessionIsShared(session_is_shared)
            }
            IDracServerMessage::VFlashPartitionList(vflash_partition_list) => {
                IDracServerMessage::VFlashPartitionList(vflash_partition_list)
            }
            IDracServerMessage::VFlashBootSelection(vflash_boot_selection) => {
                IDracServerMessage::VFlashBootSelection(vflash_boot_selection)
            }
        }
    }
}
