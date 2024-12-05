use ironvnc_core::{GetHint, Hint, VncSlice};
use ironvnc_idrac_pdu::client_messages::{
    BootOperation, Chat as ClientChat, FocusOut, Heartbeat, IDracClientMessage, IDracKey2Message, IDracKeyEvent,
    PowerOperation, SharingApproval, SharingRequest as ClientSharingRequest, UpdateStatistics, VFlashBoot, WindowClose,
};
use ironvnc_idrac_pdu::server_messages::{
    Chat as ServerChat, ClientExit, ClientListAuthKey, ConnectedClient, FirstBootDevice, FpsData, GracefulShutdown,
    HostPowerState, IDracServerMessage, IDracString, Key2Request, KeyboardLedStatus, NewClientJoined, SessionIsShared,
    SharingRequest as ServerSharingRequest, SharingRequestApproved, StatisticsData, SystemLockdown,
    VFlashBootSelection, VFlashPartitionList,
};
use ironvnc_idrac_pdu::{AccessMode, BootOption, PowerOption};
use proptest::array::{uniform, uniform16, uniform24, uniform32};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::rfb::{payload, vnc_string};

pub fn any_payload() -> impl Strategy<Value = (&'static dyn Hint, Vec<u8>)> {
    prop_oneof![
        payload(server_message()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(client_message()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(key2_message()).prop_map(|(message, payload)| (message.hint(), payload)),
        payload(key_event()).prop_map(|(message, payload)| (message.hint(), payload)),
    ]
    .no_shrink()
}

pub fn client_message() -> impl Strategy<Value = IDracClientMessage<'static>> {
    prop_oneof![
        heartbeat().prop_map(IDracClientMessage::Heartbeat),
        client_sharing_request().prop_map(IDracClientMessage::SharingRequest),
        sharing_approval().prop_map(IDracClientMessage::SharingApproval),
        power_operation().prop_map(IDracClientMessage::PowerOperation),
        boot_operation().prop_map(IDracClientMessage::BootOperation),
        client_chat().prop_map(IDracClientMessage::Chat),
        vflash_boot().prop_map(IDracClientMessage::VFlashBoot),
        update_statistics().prop_map(IDracClientMessage::UpdateStatistics),
        focus_out().prop_map(IDracClientMessage::FocusOut),
        window_close().prop_map(IDracClientMessage::WindowClose),
    ]
}

pub fn server_message() -> impl Strategy<Value = IDracServerMessage<'static>> {
    prop_oneof![
        client_list_auth_key().prop_map(IDracServerMessage::ClientListAuthKey),
        keyboard_led_status().prop_map(IDracServerMessage::KeyboardLedStatus),
        host_power_state().prop_map(IDracServerMessage::HostPowerState),
        first_boot_device().prop_map(IDracServerMessage::FirstBootDevice),
        fps_data().prop_map(IDracServerMessage::FpsData),
        statistics_data().prop_map(IDracServerMessage::StatisticsData),
        server_sharing_request().prop_map(IDracServerMessage::SharingRequest),
        sharing_request_approved().prop_map(IDracServerMessage::SharingRequestApproved),
        new_client_joined().prop_map(IDracServerMessage::NewClientJoined),
        client_exit().prop_map(IDracServerMessage::ClientExit),
        system_lockdown().prop_map(IDracServerMessage::SystemLockdown),
        graceful_shutdown().prop_map(IDracServerMessage::GracefulShutdown),
        server_chat().prop_map(IDracServerMessage::Chat),
        key2_request_from_server().prop_map(IDracServerMessage::Key2Request),
        session_is_shared().prop_map(IDracServerMessage::SessionIsShared),
        vflash_partition_list().prop_map(IDracServerMessage::VFlashPartitionList),
        vflash_boot_selection().prop_map(IDracServerMessage::VFlashBootSelection),
    ]
}

fn user_name() -> impl Strategy<Value = IDracString<256>> {
    uniform(any::<u8>()).prop_map(IDracString)
}

fn ip_address() -> impl Strategy<Value = IDracString<64>> {
    uniform(any::<u8>()).prop_map(IDracString)
}

fn vflash_label() -> impl Strategy<Value = IDracString<6>> {
    uniform(any::<u8>()).prop_map(IDracString)
}

pub fn connected_client() -> impl Strategy<Value = ConnectedClient> {
    (any::<u32>(), user_name(), ip_address()).prop_map(|(client_id, user_name, ip_address)| ConnectedClient {
        client_id,
        user_name,
        ip_address,
    })
}

pub fn client_list_auth_key() -> impl Strategy<Value = ClientListAuthKey> {
    (
        any::<u32>(),
        uniform32(any::<u8>()),
        any::<u32>(),
        any::<u32>(),
        user_name(),
        ip_address(),
        vec(connected_client(), 0..5),
    )
        .prop_map(
            |(auth_key, key2, client_id, user_prev, user_name, mut ip_address, mut connected_clients)| {
                if connected_clients.is_empty() {
                    ip_address.0[63] = 0;
                } else {
                    let len = connected_clients.len();
                    connected_clients[len - 1].ip_address.0[63] = 0;
                }

                ClientListAuthKey {
                    auth_key,
                    key2,
                    client_id,
                    user_prev,
                    user_name,
                    ip_address,
                    connected_clients,
                }
            },
        )
}

pub fn keyboard_led_status() -> impl Strategy<Value = KeyboardLedStatus> {
    any::<u8>().prop_map(|led_status| KeyboardLedStatus { led_status })
}

pub fn power_option() -> impl Strategy<Value = PowerOption> {
    prop_oneof![
        Just(PowerOption::GRACEFUL_SHUTDOWN),
        Just(PowerOption::OFF_SYSTEM),
        Just(PowerOption::WARM_BOOT),
        Just(PowerOption::COLD_BOOT),
        Just(PowerOption::ON_SYSTEM),
    ]
}

pub fn host_power_state() -> impl Strategy<Value = HostPowerState> {
    power_option().prop_map(|power_state| HostPowerState { power_state })
}

pub fn boot_option() -> impl Strategy<Value = BootOption> {
    prop_oneof![
        Just(BootOption::NORMAL),
        Just(BootOption::PXE),
        Just(BootOption::BIOS_SETUP),
        Just(BootOption::LOCAL_FLOPPY),
        Just(BootOption::LOCAL_CD_DVD),
        Just(BootOption::HDD),
        Just(BootOption::VIRTUAL_FLOPPY),
        Just(BootOption::VIRTUAL_CD_DVD_ISO),
        Just(BootOption::LOCAL_SDCARD),
        Just(BootOption::LIFECYCLE_CONTROLLER),
        Just(BootOption::BIOS_BOOTMANAGER),
        Just(BootOption::UEFI_DEVICEPATH),
        Just(BootOption::UEFI_HTTP),
        Just(BootOption::VIRTUAL_NETWORK_FILE_ONE),
        Just(BootOption::VIRTUAL_NETWORK_FILE_TWO),
    ]
}

pub fn first_boot_device() -> impl Strategy<Value = FirstBootDevice> {
    boot_option().prop_map(|boot_device| FirstBootDevice { boot_device })
}

pub fn fps_data() -> impl Strategy<Value = FpsData> {
    any::<u16>().prop_map(|frame_rate| FpsData { frame_rate })
}

pub fn statistics_data() -> impl Strategy<Value = StatisticsData> {
    (any::<u16>(), any::<u16>(), any::<u16>()).prop_map(|(frame_rate, compression, packet_rate)| StatisticsData {
        frame_rate,
        compression,
        packet_rate,
    })
}

pub fn server_sharing_request() -> impl Strategy<Value = ServerSharingRequest> {
    (any::<u32>(), user_name()).prop_map(|(sender_client_id, client_name)| ServerSharingRequest {
        sender_client_id,
        client_name,
    })
}

pub fn access_mode() -> impl Strategy<Value = AccessMode> {
    prop_oneof![
        Just(AccessMode::FULL_ACCESS),
        Just(AccessMode::READ_ONLY_ACCESS),
        Just(AccessMode::DENY_ACCESS),
    ]
}

pub fn sharing_request_approved() -> impl Strategy<Value = SharingRequestApproved> {
    access_mode().prop_map(|approved_mode| SharingRequestApproved { approved_mode })
}

pub fn new_client_joined() -> impl Strategy<Value = NewClientJoined> {
    (any::<u32>(), user_name(), ip_address()).prop_map(|(client_id, client_name, ip_address)| NewClientJoined {
        client_id,
        client_name,
        ip_address,
    })
}

pub fn client_exit() -> impl Strategy<Value = ClientExit> {
    any::<u32>().prop_map(|client_id| ClientExit { client_id })
}

pub fn system_lockdown() -> impl Strategy<Value = SystemLockdown> {
    any::<u8>().prop_map(|system_lockdown_status| SystemLockdown { system_lockdown_status })
}

pub fn graceful_shutdown() -> impl Strategy<Value = GracefulShutdown> {
    prop_oneof![
        Just(GracefulShutdown::TERMINATED_VIA_WEB_CONSOLE),
        Just(GracefulShutdown::SHARING_REQUEST_TIMEOUT),
        Just(GracefulShutdown::NO_RESPONSE_FROM_CLIENT),
        Just(GracefulShutdown::ERROR_CODE_PRIVILEGE_NOT_DEFINED),
    ]
}

pub fn server_chat() -> impl Strategy<Value = ServerChat<'static>> {
    (any::<u32>(), user_name(), vec(1..=255u8, 0..64)).prop_map(|(client_id, client_name, mut message)| {
        // Since this data represents the UTF-16 encoded string, we must ensure that its length is divisible by 2.
        message.extend_from_within(..);
        ServerChat {
            client_id,
            client_name,
            message: VncSlice::from(message),
        }
    })
}

pub fn key2_request_from_server() -> impl Strategy<Value = Key2Request> {
    Just(Key2Request)
}

pub fn session_is_shared() -> impl Strategy<Value = SessionIsShared> {
    Just(SessionIsShared)
}

pub fn vflash_partition_list() -> impl Strategy<Value = VFlashPartitionList> {
    uniform16(vflash_label()).prop_map(|labels| VFlashPartitionList { labels })
}

pub fn vflash_boot_selection() -> impl Strategy<Value = VFlashBootSelection> {
    vflash_label().prop_map(|label| VFlashBootSelection { label })
}

pub fn key2_message() -> impl Strategy<Value = IDracKey2Message> {
    uniform24(any::<u8>()).prop_map(|key2| IDracKey2Message { key2 })
}

pub fn heartbeat() -> impl Strategy<Value = Heartbeat> {
    Just(Heartbeat)
}

pub fn client_sharing_request() -> impl Strategy<Value = ClientSharingRequest> {
    Just(ClientSharingRequest)
}

pub fn sharing_approval() -> impl Strategy<Value = SharingApproval> {
    (access_mode(), any::<u32>()).prop_map(|(approval_type, client_id)| SharingApproval {
        approval_type,
        client_id,
    })
}

pub fn power_operation() -> impl Strategy<Value = PowerOperation> {
    power_option().prop_map(|power_option| PowerOperation { power_option })
}

pub fn boot_operation() -> impl Strategy<Value = BootOperation> {
    boot_option().prop_map(|boot_option| BootOperation { boot_option })
}

pub fn client_chat() -> impl Strategy<Value = ClientChat<'static>> {
    vec(any::<u8>(), 0..128).prop_map(|message| ClientChat {
        message: VncSlice::from(message),
    })
}

pub fn vflash_boot() -> impl Strategy<Value = VFlashBoot<'static>> {
    vnc_string().prop_map(|id| VFlashBoot { id })
}

pub fn update_statistics() -> impl Strategy<Value = UpdateStatistics> {
    any::<bool>().prop_map(|state| UpdateStatistics { state })
}

pub fn focus_out() -> impl Strategy<Value = FocusOut> {
    Just(FocusOut)
}

pub fn window_close() -> impl Strategy<Value = WindowClose> {
    Just(WindowClose)
}

pub fn key_event() -> impl Strategy<Value = IDracKeyEvent> {
    (any::<bool>(), any::<u8>(), any::<u32>()).prop_map(|(down, led_status, keysym)| IDracKeyEvent {
        down,
        led_status,
        keysym,
    })
}
