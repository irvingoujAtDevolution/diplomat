use anyhow::Context as _;
use ironvnc_chat::action::ChatAction;
use ironvnc_core::{Decode as _, Encode as _, Error, FindLength as _, TypeTag as _, VncSlice, VncStr, WriteBuf};
use ironvnc_idrac_pdu::client_messages::{
    BootOperation, Chat, FocusOut, Heartbeat, IDracClientMessage, IDracKey2Message, IDracKeyEvent, Key2,
    PowerOperation, SharingApproval, SharingRequest, UpdateStatistics, VFlashBoot, WindowClose,
};
use ironvnc_idrac_pdu::server_messages::{GracefulShutdown, IDracServerMessage};
use ironvnc_idrac_pdu::{AccessMode, BootOption, PowerOption};
use ironvnc_rfc6143_impl::KeyAction;
use ironvnc_session::{
    ChatEvent, MessageHandler, Session, SessionAction, SessionCtx, SessionEvent, SessionPreset, SessionResult,
    make_action_handler,
};
use tracing::debug;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IDracContext {
    pub vcsid2: Key2,
    pub client_id: Option<u32>,
    pub request_shared_session: bool,
    pub sharing_approval_mode: AccessMode,
}

#[derive(Debug)]
pub struct IDracPreset {
    pub ctx: IDracContext,
}

impl IDracPreset {
    pub fn new(vcsid2: Key2, request_shared_session: bool, sharing_approval_mode: AccessMode) -> IDracPreset {
        IDracPreset {
            ctx: IDracContext {
                vcsid2,
                client_id: None,
                request_shared_session,
                sharing_approval_mode,
            },
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct ChatActive;

impl SessionPreset for IDracPreset {
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        session.ctx_mut().extensions.insert(self.ctx);

        session.register_message_handler(IDracServerMessageHandler);

        session.register_action_handler(make_action_handler(on_chat_action));
        session.register_action_handler(make_action_handler(on_power_operation_action));
        session.register_action_handler(make_action_handler(on_boot_operation_action));
        session.register_action_handler(make_action_handler(on_vflash_boot_action));
        session.register_action_handler(make_action_handler(on_statistics_update_action));

        session.add_shutdown_handler(on_shutdown);

        Ok(())
    }

    fn post_apply(&mut self, session: &mut Session) {
        session.register_action_handler(make_action_handler(on_key));
    }
}

struct IDracServerMessageHandler;

impl MessageHandler for IDracServerMessageHandler {
    fn interest(&self) -> u8 {
        IDracServerMessage::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        IDracServerMessage::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let message = IDracServerMessage::decode(frame)?;

        match message {
            IDracServerMessage::ClientListAuthKey(client_list_auth_key) => {
                debug!(?client_list_auth_key, "Received message");

                let idrac_data = ctx
                    .extensions
                    .get_mut::<IDracContext>()
                    .context("IDracContext must be present")?;
                idrac_data.client_id = Some(client_list_auth_key.client_id);
            }
            IDracServerMessage::KeyboardLedStatus(keyboard_led_status) => {
                debug!(?keyboard_led_status, "Received message");
            }
            IDracServerMessage::HostPowerState(host_power_state) => {
                debug!(?host_power_state, "Received message");
            }
            IDracServerMessage::FirstBootDevice(first_boot_device) => {
                debug!(?first_boot_device, "Received message");
            }
            IDracServerMessage::FpsData(fps_data) => {
                debug!(?fps_data, "Received message");
            }
            IDracServerMessage::StatisticsData(statistics_data) => {
                debug!(?statistics_data, "Received message");
            }
            IDracServerMessage::SharingRequest(sharing_request) => {
                debug!(?sharing_request, "Received message");

                let idrac_context = ctx
                    .extensions
                    .get::<IDracContext>()
                    .context("IDracContext must be present")?;
                send_sharing_approval(
                    idrac_context.sharing_approval_mode,
                    sharing_request.sender_client_id,
                    out,
                )?;
            }
            IDracServerMessage::SharingRequestApproved(sharing_request_approved) => {
                debug!(?sharing_request_approved, "Received message");

                if sharing_request_approved.approved_mode == AccessMode::DENY_ACCESS {
                    ctx.event_queue.enqueue(SessionEvent::Terminate);
                }
            }
            IDracServerMessage::NewClientJoined(new_client_joined) => {
                debug!(?new_client_joined, "Received message");
            }
            IDracServerMessage::ClientExit(client_exit) => {
                debug!(?client_exit, "Received message");
            }
            IDracServerMessage::SystemLockdown(system_lockdown) => {
                debug!(?system_lockdown, "Received message");
            }
            IDracServerMessage::GracefulShutdown(graceful_shutdown) => {
                debug!(?graceful_shutdown, "Received message");

                if graceful_shutdown == GracefulShutdown::NO_RESPONSE_FROM_CLIENT {
                    send_heartbeat(out)?;
                }
            }
            IDracServerMessage::Chat(chat) => {
                let idrac_data = ctx
                    .extensions
                    .get::<IDracContext>()
                    .context("IDracContext must be present")?;
                if let Some(id) = idrac_data.client_id
                    && id == chat.client_id
                {
                    return Ok(());
                }

                let message = chat.parse_message().collect();
                debug!(
                    "Received Chat message from {:?}({}): {}",
                    chat.client_name, chat.client_id, message
                );

                if ctx.extensions.get::<ChatActive>().is_none() {
                    ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Open));
                    ctx.extensions.insert(ChatActive);
                }
                ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Message(message)));
            }
            IDracServerMessage::Key2Request(key2_request) => {
                debug!(?key2_request, "Received message");

                let idrac_context = ctx
                    .extensions
                    .get::<IDracContext>()
                    .context("IDracContext must be present")?;
                send_key2_message(idrac_context.vcsid2, out)?;
            }
            IDracServerMessage::SessionIsShared(session_is_shared) => {
                debug!(?session_is_shared, "Received message");

                let idrac_context = ctx
                    .extensions
                    .get::<IDracContext>()
                    .context("IDracContext must be present")?;
                if idrac_context.request_shared_session {
                    send_sharing_request(out)?;
                } else {
                    ctx.event_queue.enqueue(SessionEvent::Terminate);
                }
            }
            IDracServerMessage::VFlashPartitionList(vflash_partition_list) => {
                debug!(?vflash_partition_list, "Received message");
            }
            IDracServerMessage::VFlashBootSelection(vflash_boot_selection) => {
                debug!(?vflash_boot_selection, "Received message");
            }
        }

        Ok(())
    }
}

fn send_heartbeat(out: &mut WriteBuf) -> SessionResult<()> {
    IDracClientMessage::Heartbeat(Heartbeat).encode_buf(out)?;

    Ok(())
}

fn send_sharing_request(out: &mut WriteBuf) -> SessionResult<()> {
    IDracClientMessage::SharingRequest(SharingRequest).encode_buf(out)?;

    Ok(())
}

fn send_sharing_approval(approval_type: AccessMode, client_id: u32, out: &mut WriteBuf) -> SessionResult<()> {
    IDracClientMessage::SharingApproval(SharingApproval {
        approval_type,
        client_id,
    })
    .encode_buf(out)?;

    Ok(())
}

fn send_key2_message(key2: Key2, out: &mut WriteBuf) -> SessionResult<()> {
    IDracKey2Message { key2 }.encode_buf(out)?;

    Ok(())
}

fn on_chat_action(action: ChatAction, ctx: &mut SessionCtx, out: &mut WriteBuf) -> SessionResult<()> {
    match action {
        ChatAction::Message(message) => {
            IDracClientMessage::Chat(Chat {
                message: VncSlice::from_bytes(
                    message
                        .encode_utf16()
                        .flat_map(|codepoint| codepoint.to_le_bytes())
                        .collect(),
                ),
            })
            .encode_buf(out)?;
        }
        ChatAction::Close => {
            ctx.extensions.remove::<ChatActive>();
        }
        ChatAction::Open => {
            ctx.extensions.insert(ChatActive);
        }
    }

    Ok(())
}

#[derive(Clone)]
pub struct PowerOperationAction {
    pub option: PowerOption,
}

impl SessionAction for PowerOperationAction {}

fn on_power_operation_action(
    PowerOperationAction { option }: PowerOperationAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    IDracClientMessage::PowerOperation(PowerOperation { power_option: option }).encode_buf(out)?;

    Ok(())
}

#[derive(Clone)]
pub struct BootOperationAction {
    pub option: BootOption,
}

impl SessionAction for BootOperationAction {}

fn on_boot_operation_action(
    BootOperationAction { option }: BootOperationAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    IDracClientMessage::BootOperation(BootOperation { boot_option: option }).encode_buf(out)?;

    Ok(())
}

#[derive(Clone)]
pub struct VFlashBootAction {
    pub id: String,
}

impl SessionAction for VFlashBootAction {}

fn on_vflash_boot_action(VFlashBootAction { id }: VFlashBootAction, out: &mut WriteBuf) -> SessionResult<()> {
    IDracClientMessage::VFlashBoot(VFlashBoot { id: VncStr::from(id) }).encode_buf(out)?;

    Ok(())
}

#[derive(Clone)]
pub struct UpdateStatisticsAction {
    pub state: bool,
}

impl SessionAction for UpdateStatisticsAction {}

fn on_statistics_update_action(
    UpdateStatisticsAction { state }: UpdateStatisticsAction,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    IDracClientMessage::UpdateStatistics(UpdateStatistics { state }).encode_buf(out)?;

    Ok(())
}

fn on_key(KeyAction { is_down, key }: KeyAction, out: &mut WriteBuf) -> SessionResult<()> {
    // This value is hardcoded in FreeVNC. We do the same.
    //
    // FreeVNC reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vnc.c#L1393
    const IDRAC_LED_STATUS: u8 = 128;

    IDracKeyEvent {
        down: is_down,
        led_status: IDRAC_LED_STATUS,
        keysym: key.raw(),
    }
    .encode_buf(out)?;

    Ok(())
}

fn on_shutdown(out: &mut WriteBuf) -> SessionResult<()> {
    IDracClientMessage::WindowClose(WindowClose).encode_buf(out)?;
    IDracClientMessage::FocusOut(FocusOut).encode_buf(out)?;

    Ok(())
}

pub fn transfer_session_state(from: &mut Session, to: &mut Session) {
    to.ctx_mut()
        .event_queue
        .extend(core::mem::take(&mut from.ctx_mut().event_queue));
    to.ctx_mut()
        .extensions
        .extend(core::mem::take(&mut from.ctx_mut().extensions));
}
