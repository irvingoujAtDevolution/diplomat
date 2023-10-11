use ironvnc_input::KeySym;

#[derive(Debug)]
pub enum InputEvent {
    WindowResize { width: u32, height: u32 },
    WindowClosed,
    RedrawRequested,
    KeyEvent { is_down: bool, key: KeySym },
    PointerMoved { x_pos: f64, y_pos: f64 },
    MouseButton { is_down: bool }, // TODO: Handle mouse button
    ClientCutText(()),             // TODO: ironvnc_pdu::client::ClientCutText
}

pub trait InputHandler {
    fn on_event(&mut self, event: InputEvent);

    fn is_closed(&self) -> bool;
}

pub struct InputCallback {
    inner: Box<dyn InputHandler>,
}

impl InputCallback {
    pub fn new<T: InputHandler + 'static>(handler: T) -> Self {
        Self::from(Box::new(handler) as Box<dyn InputHandler>)
    }
}

impl From<Box<dyn InputHandler>> for InputCallback {
    fn from(value: Box<dyn InputHandler>) -> Self {
        Self { inner: value }
    }
}

impl InputHandler for InputCallback {
    fn on_event(&mut self, event: InputEvent) {
        self.inner.on_event(event);
    }

    fn is_closed(&self) -> bool {
        self.inner.is_closed()
    }
}
