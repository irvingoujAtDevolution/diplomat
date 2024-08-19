use ironvnc_iced::{Color, DisplaySelectUi, IcedWindow, Theme};
use ironvnc_softbuffer::{
    ChildWindow, RemoteDisplay, SelectDisplay, SelectDisplayFactory, Window, WindowEvent, WindowId,
};

use crate::vnc_ui_event_handler::VncUiEventHandler;

pub struct NativeDisplaySelect {
    display_select_modal: IcedWindow<DisplaySelectUi<VncUiEventHandler>>,
}

impl SelectDisplay for NativeDisplaySelect {}

impl ChildWindow for NativeDisplaySelect {
    fn process_window_event(&mut self, event: WindowEvent) -> anyhow::Result<()> {
        self.display_select_modal.process_winit_event(event)
    }

    fn poll_events(&mut self) -> anyhow::Result<()> {
        self.display_select_modal.update()
    }

    fn window_id(&self) -> WindowId {
        self.display_select_modal.window_id()
    }
}

pub struct NativeDisplaySelectFactory {
    vnc_ui_event_handler: VncUiEventHandler,
}

impl NativeDisplaySelectFactory {
    pub fn new(vnc_ui_event_handler: VncUiEventHandler) -> Self {
        Self { vnc_ui_event_handler }
    }
}

impl SelectDisplayFactory for NativeDisplaySelectFactory {
    fn create(&self, window: Window, displays: Vec<(u32, RemoteDisplay)>) -> anyhow::Result<Box<dyn SelectDisplay>> {
        let iced_window = IcedWindow::new(
            DisplaySelectUi::new(self.vnc_ui_event_handler.clone(), displays),
            Theme::Dracula,
            window,
            Color::from_rgb8(43, 42, 51),
        )?;
        Ok(Box::new(NativeDisplaySelect {
            display_select_modal: iced_window,
        }))
    }
}
