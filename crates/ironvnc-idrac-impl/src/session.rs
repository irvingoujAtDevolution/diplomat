use anyhow::Context;
use ironvnc_chat::action::ChatAction;
use ironvnc_core::{Decode, Encode, Error, FindLength, TypeTag, WriteBuf};
use ironvnc_idrac_pdu::client_messages::{
    Heartbeat, IDracClientMessage, IDracKey2Message, Key2, SharingApproval, SharingRequest,
};
use ironvnc_idrac_pdu::server_messages::{GracefulShutdown, IDracServerMessage};
use ironvnc_idrac_pdu::AccessMode;
use ironvnc_session::{
    make_action_handler, ChatEvent, MessageHandler, Session, SessionCtx, SessionEvent, SessionPreset, SessionResult,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IDracData {
    pub vcsid2: Key2,
    pub request_shared_session: bool,
    pub sharing_approval_mode: AccessMode,
}

#[derive(Debug)]
pub struct IDracPreset {
    pub data: IDracData,
}

impl IDracPreset {
    pub fn new(vcsid2: Key2, request_shared_session: bool, sharing_approval_mode: AccessMode) -> IDracPreset {
        IDracPreset {
            data: IDracData {
                vcsid2,
                request_shared_session,
                sharing_approval_mode,
            },
        }
    }
}

struct ChatActive;

impl SessionPreset for IDracPreset {
    fn apply(&mut self, session: &mut Session) {
        session.ctx.extensions.insert(self.data);

        session.register_message_handler(IDracServerMessageHandler);

        session.register_action_handler(make_action_handler(on_chat_action));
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

                let idrac_data = ctx.extensions.get::<IDracData>().context("IDracData must be present")?;
                send_sharing_approval(idrac_data.sharing_approval_mode, sharing_request.sender_client_id, out)?;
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
                let message = char::decode_utf16(chat.message_codepoints())
                    .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
                    .collect();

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

                let idrac_data = ctx.extensions.get::<IDracData>().context("IDracData must be present")?;
                send_key2_message(idrac_data.vcsid2, out)?;
            }
            IDracServerMessage::SessionIsShared(session_is_shared) => {
                debug!(?session_is_shared, "Received message");

                let idrac_data = ctx.extensions.get::<IDracData>().context("IDracData must be present")?;
                if idrac_data.request_shared_session {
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

fn on_chat_action(action: ChatAction, ctx: &mut SessionCtx) -> SessionResult<()> {
    match action {
        ChatAction::Message(_message) => todo!(),
        ChatAction::Close => {
            ctx.extensions.remove::<ChatActive>();
        }
        ChatAction::Open => (),
    }

    Ok(())
}
