use ironvnc_softbuffer::{Chat, ChatFactory, ChildWindow, Window, WindowId};
use ironvnc_ui::{ChatMessage, ChatUi, Color, IcedWindow, Theme};

use crate::vnc_ui_event_handler::VncUiEventHandler;

pub struct NativeChat {
    chat: IcedWindow<ChatUi<VncUiEventHandler>>,
}

impl ChildWindow for NativeChat {
    fn process_window_event(&mut self, event: ironvnc_softbuffer::WindowEvent) -> anyhow::Result<()> {
        self.chat.process_winit_event(event)
    }

    fn poll_events(&mut self) -> anyhow::Result<()> {
        self.chat.update()
    }

    fn window_id(&self) -> WindowId {
        self.chat.window_id()
    }
}

impl Chat for NativeChat {
    fn update(&mut self, message: String) -> anyhow::Result<()> {
        self.chat.process_message(ChatMessage::ServerMessage(message))?;

        Ok(())
    }
}

pub struct NativeChatFactory {
    vnc_ui_event_handler: VncUiEventHandler,
}

impl NativeChatFactory {
    pub fn new(vnc_ui_event_handler: VncUiEventHandler) -> Self {
        Self { vnc_ui_event_handler }
    }
}

impl ChatFactory for NativeChatFactory {
    fn create(&self, window: Window) -> anyhow::Result<Box<dyn Chat>> {
        let iced_window = IcedWindow::new(
            ChatUi::new(self.vnc_ui_event_handler.clone()),
            Theme::Dracula,
            window,
            Color::from_rgb8(43, 42, 51),
        )?;
        Ok(Box::new(NativeChat { chat: iced_window }))
    }
}
