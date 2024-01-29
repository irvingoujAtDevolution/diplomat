use ironrdp_cliprdr::backend::{
    ClipboardMessage as CliprdrMessage, ClipboardMessageProxy as CliprdrMessageSender, CliprdrBackendFactory,
};
use ironvnc_rfc6143_pdu::clipboard::{OwnedVncClipboard, VncClipboard as VncClipboardMessage};
use tracing::error;

mod extended;
mod format_conversion;
mod format_mapping;
mod text_only;

/// Trait for sending client [`VncClipboardMessage`] messages to the VNC server.
pub trait ClientClipboardMessageSender {
    fn send_clipboard_message(&self, message: OwnedVncClipboard);
}

/// Underlying proxy implementation. This trait is used to abstract away the fact that there are
/// two different clipboard implementations - text-only(rfc6142) and extended(rfbext).
trait ProxyImpl {
    /// Called by the proxy when a new cliprdr message is received. Optionally returns a message
    /// which should be sent to the VNC server.
    fn on_process_cliprdr(&mut self, event: CliprdrMessage) -> anyhow::Result<Option<OwnedVncClipboard>>;
    /// Called by the proxy when a new vnc clipboard message is received. Optionally returns a
    /// which should be sent to the VNC server.
    fn on_process_vnc(&mut self, event: VncClipboardMessage<'_>) -> anyhow::Result<Option<OwnedVncClipboard>>;
}

enum CliprdrProxyEvent {
    Cliprdr(CliprdrMessage),
    Vnc(OwnedVncClipboard),
    Terminate,
}

#[derive(Debug)]
pub struct CliprdrProxyRx {
    rx: tokio::sync::mpsc::UnboundedReceiver<CliprdrProxyEvent>,
}

#[derive(Debug, Clone)]
pub struct CliprdrProxyTx {
    tx: tokio::sync::mpsc::UnboundedSender<CliprdrProxyEvent>,
}

impl CliprdrProxyTx {
    /// Send terminate event to the proxy. This will cause the proxy to exit [`CliprdrProxy::run`]
    pub fn send_terminate(&self) {
        match self.tx.send(CliprdrProxyEvent::Terminate) {
            Ok(()) => {}
            Err(error) => error!(error = %error, "Error while sending terminate event to the clipboard proxy"),
        }
    }

    pub fn send_vnc_message(&self, message: OwnedVncClipboard) {
        match self.tx.send(CliprdrProxyEvent::Vnc(message)) {
            Ok(()) => {}
            Err(error) => error!(error = %error, "Error while sending VNC clipboard message to the clipboard proxy"),
        }
    }
}

impl CliprdrMessageSender for CliprdrProxyTx {
    fn send_clipboard_message(&self, message: CliprdrMessage) {
        match self.tx.send(CliprdrProxyEvent::Cliprdr(message)) {
            Ok(()) => {}
            Err(error) => {
                error!(error = %error, "Error while sending CLIPRDR clipboard message to the clipboard proxy")
            }
        }
    }
}

/// Creates new cliprdr channel for communication with the backend. Tx side allows sending
/// messages both from the VNC server and the CLIPRDR backend.
pub fn cliprdr_proxy_channel() -> (CliprdrProxyTx, CliprdrProxyRx) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    (CliprdrProxyTx { tx }, CliprdrProxyRx { rx })
}

/// Clipboard proxy implementation. This struct is responsible for handling messages from both
/// cliprdr backend and VNC server and translating them to each other.
///
/// CliprdrProxy instance could only be created by OS-specific clipboard backends (e.g.
/// [`crate::WinClipboard`]).
pub struct CliprdrProxy {
    cliprdr_factory: Box<dyn CliprdrBackendFactory + Send>,

    proxy_impl: Box<dyn ProxyImpl + Send>,
    upgraded: bool,

    rx: tokio::sync::mpsc::UnboundedReceiver<CliprdrProxyEvent>,
    tx: Box<dyn ClientClipboardMessageSender + Send>,
}

impl CliprdrProxy {
    /// Creates new cliprdr proxy instance.
    ///
    /// # Arguments
    ///
    /// * `cliprdr_factory` - cliprdr backend factory provided by the OS-specific clipboard implementation.
    /// * `proxy_rx` - receiving side of the channel created by [`cliprdr_proxy_channel`].
    /// * `client_tx` - transmitting side of the channel, which will be used to send messages to
    /// the VNC server.
    pub fn new(
        cliprdr_factory: Box<dyn CliprdrBackendFactory + Send>,
        proxy_rx: CliprdrProxyRx,
        client_tx: Box<dyn ClientClipboardMessageSender + Send>,
    ) -> Self {
        let cliprdr = cliprdr_factory.build_cliprdr_backend();

        Self {
            cliprdr_factory,

            proxy_impl: Box::new(text_only::TextOnlyProxyImpl::new(cliprdr)),
            upgraded: false,

            rx: proxy_rx.rx,
            tx: client_tx,
        }
    }

    /// Start clipboard proxy event loop. Processing stops when [`CliprdrProxyTx::send_terminate`]
    /// is called.
    pub async fn run(mut self) {
        while let Some(event) = self.rx.recv().await {
            let action = match event {
                CliprdrProxyEvent::Cliprdr(message) => self.process_cliprdr_message(message),
                CliprdrProxyEvent::Vnc(message) => self.process_vnc_message(message),
                CliprdrProxyEvent::Terminate => break,
            };

            match action {
                Ok(Some(message)) => {
                    self.tx.send_clipboard_message(message);
                }
                Ok(None) => {}
                Err(error) => {
                    error!(error = %error, "Error while processing clipboard proxy message");
                }
            }
        }
    }

    /// Process incoming cliprdr message. Optionally returns a message which should be sent to the
    /// VNC server.
    fn process_cliprdr_message(&mut self, message: CliprdrMessage) -> anyhow::Result<Option<OwnedVncClipboard>> {
        self.proxy_impl.on_process_cliprdr(message)
    }

    /// Process incoming VNC clipboard message. Optionally returns a message which should be sent
    /// to the VNC server.
    fn process_vnc_message(&mut self, message: VncClipboardMessage<'_>) -> anyhow::Result<Option<OwnedVncClipboard>> {
        match message {
            VncClipboardMessage::Text(_) => self.proxy_impl.on_process_vnc(message),
            VncClipboardMessage::Extended(_) => {
                if !self.upgraded {
                    let cliprdr = self.cliprdr_factory.build_cliprdr_backend();
                    self.proxy_impl = Box::new(extended::ExtendedProxyImpl::new(cliprdr));
                    self.upgraded = true;
                }

                self.proxy_impl.on_process_vnc(message)
            }
        }
    }
}
