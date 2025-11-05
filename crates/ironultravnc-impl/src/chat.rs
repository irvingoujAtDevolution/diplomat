use alloc::string::String;

use ironultravnc_pdu::chat::{UltraChatCommand, UltraChatMessage};
use ironvnc_chat::action::ChatAction;
use ironvnc_core::{Decode as _, Encode as _, Error, FindLength as _, TypeTag as _, VncStr, WriteBuf};
use ironvnc_session::{ChatEvent, MessageHandler, SessionCtx, SessionEvent, SessionResult};

pub(crate) fn on_client_chat_action(action: ChatAction, out: &mut WriteBuf) -> SessionResult<()> {
    let message = match action {
        ChatAction::Message(mut message) => {
            // UltraVNC expects each incoming messages to take a single line otherwise the messages end up
            // be wrapped into a single line. We need to add a Windows new line to each message.
            message.push_str("\r\n");
            UltraChatMessage::Text(VncStr::from_bytes(message.into_bytes()))
        }
        ChatAction::Open => UltraChatMessage::Command(UltraChatCommand::Open),
        ChatAction::Close => UltraChatMessage::Command(UltraChatCommand::Close),
    };

    message.encode_buf(out)?;

    Ok(())
}

pub(crate) struct UltraChatMessageHandler;

impl MessageHandler for UltraChatMessageHandler {
    fn interest(&self) -> u8 {
        UltraChatMessage::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraChatMessage::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
        let message = UltraChatMessage::decode(frame)?;
        match message {
            UltraChatMessage::Text(text) => {
                // UltraVNC sends messages with Windows style newlines ("\r\n") present.
                // We want the messages to be without newlines, so it's why they're removed here.
                let text = String::from_utf8_lossy(text.as_bytes()).replace(['\r', '\n'], "");

                ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Message(text)))
            }
            UltraChatMessage::Command(command) => match command {
                UltraChatCommand::Open => {
                    ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Open));
                    UltraChatMessage::Command(UltraChatCommand::Open).encode_buf(out)?;
                }
                UltraChatCommand::Finish | UltraChatCommand::Close => {
                    ctx.event_queue.enqueue(SessionEvent::Chat(ChatEvent::Finish))
                }
            },
        }

        Ok(())
    }
}
