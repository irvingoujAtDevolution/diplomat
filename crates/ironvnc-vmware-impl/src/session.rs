use ironvnc_core::{Decode, Encode, Error, FindLength, TypeTag, WriteBuf};
use ironvnc_session::{MessageHandler, Session, SessionCtx, SessionPreset, SessionResult};
use ironvnc_vmware_pdu::client_messages::{ClientCaps, VmrcClientMessage};
use ironvnc_vmware_pdu::server_messages::{ServerCaps, VmrcServerMessage};

pub struct VmrcPreset;

impl SessionPreset for VmrcPreset {
    fn apply(&mut self, session: &mut Session) {
        session.register_message_handler(ServerMessageHandler);
    }
}

struct ServerMessageHandler;
impl MessageHandler for ServerMessageHandler {
    fn interest(&self) -> u8 {
        VmrcServerMessage::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        VmrcServerMessage::find_frame_length(bytes)
    }

    fn handle(&mut self, _: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let message = VmrcServerMessage::decode(frame)?;

        match message {
            VmrcServerMessage::Caps(caps) => {
                debug!(?caps, "Server sent supported");
                // FreeVNC handles only these two caps.
                //
                // Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L1016-L1031
                if caps.contains(ServerCaps::CLIENT_CAPS) {
                    send_client_caps(out)?;
                } else if caps.contains(ServerCaps::UPDATE_CACHE_INFO) {
                    info!("Server requested cache info update");
                }
            }
            VmrcServerMessage::Audio(audio) => {
                debug!(?audio, "Received message");
            }
            VmrcServerMessage::AudioMixer(audio_mixer) => {
                debug!(?audio_mixer, "Received message");
            }
            VmrcServerMessage::Heartbeat(heartbeat) => {
                debug!(?heartbeat, "Received message");
            }
        }

        Ok(())
    }
}

fn send_client_caps(out: &mut WriteBuf) -> SessionResult<()> {
    // FreeVNC propagate only these caps.
    //
    // Reference: https://github.com/Devolutions/freevnc/blob/9a0c564450afb777346da1904e890a02dd6b1be4/libfreevnc/vmrc.c#L966
    let caps = ClientCaps::HEARTBEAT | ClientCaps::AUDIO_ACK | ClientCaps::SET_RECONNECT_TOKEN;
    VmrcClientMessage::Caps(caps).encode_buf(out)?;

    Ok(())
}
