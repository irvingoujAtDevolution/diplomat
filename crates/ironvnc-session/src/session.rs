use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::TypeId;
use core::str::FromStr;

use anyhow::{Context as _, Error, anyhow};
use ironvnc_core::{
    DecodeWithContext as _, Encode as _, EncodingId, EncodingSet, FindLengthWithCtx as _, Map, PixelFormat,
    TypeTag as _, VncString, WriteBuf, cast_int,
};
use ironvnc_graphics::{COLOR_DARK, Framebuffer, PixelLayout, PointerIcon};
use ironvnc_rfc6143_pdu::client::{FramebufferUpdateRequest, MouseButtonMask};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;
use ironvnc_rfc6143_pdu::server::{FramebufferUpdate, FramebufferUpdateContext};
use tracing::{trace, warn};

use crate::{
    ActionHandler, EventQueue, Extensions, FramebufferOp, FramebufferOpQueue, FramebufferUpdateHandler, IntoBox,
    MessageHandler, RectangleHandler, SessionAction, SessionBuilder, SessionEvent, SessionResult, ShutdownHandler,
};

pub const MAIN_SCREEN_ID: u32 = 0;

/// A generic, sans-IO framework for a VNC (or RFB) session
///
/// As the RFB protocol is a truly "thin client" protocol, there are very few requirements for the client.
/// [RFC 6143], which defines the RFB protocol, describes the minimal set of non-optional features.
/// Everything else is basically an extension.
///
/// In line with this streamlined feature set, our implementation also embraces simplicity and prioritizes modularity.
/// Instead of handling everything out of the box, the user is expected to register handlers for
/// managing various features:
///
/// - [`MessageHandler`], for processing server messages.
/// - [`RectangleHandler`], for processing framebuffer updates.
/// - [`ActionHandler`], for processing client interactions, typically input from the end user
///   (e.g.: keyboard input, etc).
///
/// All the handlers are stored in an erased way. This is good for compilation time and binary size,
/// and crucially, allows extensions to be decoupled from each other.
///
/// API-wise, when registering a handler, if there is already another handler with the same interest, this other one is
/// unregistered and returned. It’s also possible to manually unregister any handler for a specific interest, and
/// to retrieve an erased version of it.
/// This enables the following patterns:
///
/// - Temporarily override a handler with another by restoring the original later.
/// - Decorate the original handler by wrapping it.
///
/// It is encouraged to provide one or multiple [`SessionPreset`](crate::SessionPreset)s in implementing crates
/// so that user code don’t have to register all the handlers manually when initializing the session.
///
/// Because this is a sans-IO interface, it is highly reusable and code written against it will
/// be too. This also [generally good for simplicity, testability and correctness](why-sans-io).
///
/// [RFC 6143]: https://datatracker.ietf.org/doc/html/rfc6143
/// [why-sans-io]: https://sans-io.readthedocs.io/how-to-sans-io.html#why-write-i-o-free-protocol-implementations
pub struct Session {
    ctx: SessionCtx,
    message_handlers: Map<u8, Box<dyn MessageHandler>>,
    rectangle_handlers: Map<EncodingId, Box<dyn RectangleHandler>>,
    action_handlers: Map<TypeId, Box<dyn ActionHandler>>,
    framebuffer_update_handler: Box<dyn FramebufferUpdateHandler>,
    shutdown_handlers: Vec<ShutdownHandler>,
}

pub struct SessionCtx {
    pub framebuffer: Framebuffer,
    pub encoding_set: Box<dyn EncodingSet>,
    /// Whether `FramebufferUpdate` messages are sent continuously or not
    pub continuous_updates: bool,
    pub pointer: PointerCtx,
    pub pointer_icon: PointerIcon,
    pub event_queue: EventQueue,
    pub framebuffer_ops: FramebufferOpQueue,
    pub extensions: Extensions,
    pub server_name: VncString,
    pub file_transfer_available: bool,
    pub file_transfer_ctx: Option<FileTransferCtx>,
    pub displays: Map<u32, DisplayCtx>,
    pub current_display_id: u32,
    pub resolution_quality: ResolutionQuality,
}

impl SessionCtx {
    pub fn current_display(&self) -> &DisplayCtx {
        #[expect(clippy::missing_panics_doc, reason = "current display is always set")]
        self.displays
            .get(&self.current_display_id)
            .expect("current display is always set")
    }

    pub fn current_display_mut(&mut self) -> &mut DisplayCtx {
        #[expect(clippy::missing_panics_doc, reason = "current display is always set")]
        self.displays
            .get_mut(&self.current_display_id)
            .expect("current display is always set")
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub enum ResolutionQuality {
    #[default]
    // Full pixel resolution
    High,
    // Scaled resolution
    Low,
}

impl FromStr for ResolutionQuality {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "low" => Ok(ResolutionQuality::Low),
            "high" => Ok(ResolutionQuality::High),
            _ => Err(anyhow!("unknown resolution quality: {s}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DisplayCtx {
    pub width: usize,
    pub height: usize,
    pub pixel_format: PixelFormat,
    pub scale_factor: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerCtx {
    pub button_mask: MouseButtonMask,
    pub x: u16,
    pub y: u16,
    pub wheel_delta_x_acc: f32,
    pub wheel_delta_y_acc: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileTransferCtx {
    pub filename: String,
    pub size: usize,
    pub transferred_bytes: usize,
    pub kind: FileTransferKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileTransferKind {
    Download,
    Upload,
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct DefaultFramebufferUpdateHandler;

impl FramebufferUpdateHandler for DefaultFramebufferUpdateHandler {
    fn request_update(&self, session: &Session, out: &mut WriteBuf) -> Result<usize, ironvnc_core::Error> {
        FramebufferUpdateRequest {
            incremental: true,
            x_position: 0,
            y_position: 0,
            width: cast_int!(session.ctx.framebuffer.width(), "FramebufferUpdateRequest", "width")?,
            height: cast_int!(session.ctx.framebuffer.height(), "FramebufferUpdateRequest", "height")?,
        }
        .encode_buf(out)
    }
}

impl Session {
    pub fn builder(server_init: Box<dyn ServerInit>, layout: PixelLayout) -> SessionBuilder {
        SessionBuilder::new(server_init, layout)
    }

    pub(crate) fn new(
        encoding_set: Box<dyn EncodingSet>,
        server_init: Box<dyn ServerInit>,
        layout: PixelLayout,
    ) -> (Self, MustPoll) {
        let session = Self {
            ctx: SessionCtx {
                framebuffer: Framebuffer::new(
                    usize::from(server_init.framebuffer_width()),
                    usize::from(server_init.framebuffer_height()),
                    layout,
                    COLOR_DARK,
                ),
                encoding_set,
                continuous_updates: false,
                pointer: PointerCtx {
                    button_mask: MouseButtonMask::empty(),
                    x: 0,
                    y: 0,
                    wheel_delta_x_acc: 0.0,
                    wheel_delta_y_acc: 0.0,
                },
                pointer_icon: PointerIcon::new_empty(),
                event_queue: EventQueue::default(),
                framebuffer_ops: FramebufferOpQueue::default(),
                extensions: Extensions::new(),
                server_name: VncString::from(server_init.name().as_bytes().to_vec()),
                file_transfer_available: false,
                file_transfer_ctx: None,
                displays: {
                    let mut map = Map::new();
                    map.insert(
                        MAIN_SCREEN_ID,
                        DisplayCtx {
                            scale_factor: 1.0,
                            pixel_format: server_init.pixel_format(),
                            width: usize::from(server_init.framebuffer_width()),
                            height: usize::from(server_init.framebuffer_height()),
                        },
                    );
                    map
                },
                current_display_id: MAIN_SCREEN_ID,
                resolution_quality: ResolutionQuality::default(),
            },
            message_handlers: Map::new(),
            rectangle_handlers: Map::new(),
            action_handlers: Map::new(),
            framebuffer_update_handler: Box::new(DefaultFramebufferUpdateHandler),
            shutdown_handlers: Vec::new(),
        };

        (session, MustPoll { _priv: () })
    }

    pub fn ctx(&self) -> &SessionCtx {
        &self.ctx
    }

    pub fn ctx_mut(&mut self) -> &mut SessionCtx {
        &mut self.ctx
    }

    /// Changes a FramebufferUpdateRequest handler
    pub fn register_request_update_handler<T>(&mut self, handler: T)
    where
        T: IntoBox<dyn FramebufferUpdateHandler>,
    {
        let handler = handler.into_box();
        self.framebuffer_update_handler = handler;
    }

    /// Registers a new message handler
    ///
    /// If there is already another handler with the same interest, it is unregistered and returned.
    pub fn register_message_handler<T>(&mut self, handler: T) -> Option<Box<dyn MessageHandler>>
    where
        T: IntoBox<dyn MessageHandler>,
    {
        let handler = handler.into_box();
        let message_type = handler.interest();
        self.message_handlers.insert(message_type, handler)
    }

    /// Unregisters any handler interested by a specific message type, returning it if any.
    pub fn unregister_message_handler(&mut self, message_type: u8) -> Option<Box<dyn MessageHandler>> {
        self.message_handlers.remove(&message_type)
    }

    /// Registers a new rectangle handler
    ///
    /// If there is already another handler with the same interest, it is unregistered and returned.
    pub fn register_rectangle_handler<T>(&mut self, handler: T) -> Option<Box<dyn RectangleHandler>>
    where
        T: IntoBox<dyn RectangleHandler>,
    {
        let handler = handler.into_box();
        let encoding_id = handler.interest();
        self.rectangle_handlers.insert(encoding_id, handler)
    }

    /// Unregisters any handler interested by a specific encoding, returning it if any.
    pub fn unregister_rectangle_handler(&mut self, interest: EncodingId) -> Option<Box<dyn RectangleHandler>> {
        self.rectangle_handlers.remove(&interest)
    }

    /// Registers a new action handler
    ///
    /// If there is already another handler with the same interest, it is unregistered and returned.
    pub fn register_action_handler<T>(&mut self, handler: T) -> Option<Box<dyn ActionHandler>>
    where
        T: IntoBox<dyn ActionHandler>,
    {
        let handler = handler.into_box();
        let type_id = handler.interest();
        self.action_handlers.insert(type_id, handler)
    }

    /// Unregisters any handler interested by a specific action type, returning it if any.
    pub fn unregister_action_handler<A: SessionAction>(&mut self) -> Option<Box<dyn ActionHandler>> {
        let type_id = TypeId::of::<A>();
        self.action_handlers.remove(&type_id)
    }

    /// Adds a new shutdown handler.
    pub fn add_shutdown_handler<F>(&mut self, handler: F)
    where
        F: FnOnce(&mut WriteBuf) -> SessionResult<()> + 'static,
    {
        self.shutdown_handlers.push(Box::new(handler));
    }

    /// Performs session shutdown related operations.
    pub fn shutdown(self, out: &mut WriteBuf) -> Result<(), Error> {
        for handler in self.shutdown_handlers {
            handler(out)?
        }

        Ok(())
    }

    /// Finds and returns the frame length by peeking at the first few bytes
    ///
    /// When `Ok(None)` is returned, it means that more bytes are required.
    pub fn find_frame_length(
        &self,
        bytes: &[u8],
        _token: &ReadyToProcess,
    ) -> Result<Option<usize>, ironvnc_core::Error> {
        if bytes.is_empty() {
            return Ok(None);
        }

        let message_type = bytes[0];

        let length = if message_type == FramebufferUpdate::MESSAGE_TYPE {
            let current_display = self.ctx.current_display();
            let ctx = FramebufferUpdateContext {
                pixel_format: current_display.pixel_format,
                encoding_set: self.ctx.encoding_set.as_ref(),
            };

            FramebufferUpdate::find_frame_length_with_ctx(bytes, &ctx)?
        } else if let Some(handler) = self.message_handlers.get(&message_type) {
            handler.find_frame_length(&self.ctx, bytes)?
        } else {
            return Err(ironvnc_core::Error::UnexpectedMessageType {
                name: "message-type",
                got: message_type,
            });
        };

        Ok(length)
    }

    /// Processes a VNC frame received from the server
    ///
    /// This method must be called with a full, non-partial frame.
    ///
    /// # Panics
    ///
    /// Calling this method on an empty frame will cause a panic.
    pub fn process_frame(
        &mut self,
        frame: &[u8],
        out: &mut WriteBuf,
        _token: ReadyToProcess,
    ) -> SessionResult<MustPoll> {
        debug_assert!(!frame.is_empty(), "frame must not be empty"); // easier to understand panic message for debug builds
        let message_type = frame[0];
        trace!(message_type, "Received message");

        if message_type == FramebufferUpdate::MESSAGE_TYPE {
            // The framebuffer update handler is special because it’s a very hot message (frequent).
            // We save one pointer indirection and a map lookup by handling it this way.
            // We explicitly do not allow overriding it, and instead rectangle handlers should be registered.

            // Pump one framebuffer operation from the queue and apply it.
            if let Some(op) = self.ctx.framebuffer_ops.inner.pop_front() {
                match op {
                    FramebufferOp::Nop => {}
                    FramebufferOp::ResizeFramebuffer {
                        width,
                        height,
                        background_color,
                    } => self.ctx.framebuffer.reset_with_color(width, height, background_color),
                    FramebufferOp::Callback(callback) => callback.call(self, out)?,
                }
            }

            let pixel_format = self.ctx.current_display().pixel_format;

            let message_ctx = FramebufferUpdateContext {
                pixel_format,
                encoding_set: self.ctx.encoding_set.as_ref(),
            };

            let framebuffer_update =
                FramebufferUpdate::decode_with_context(frame, &message_ctx).context("framebuffer update decode")?;

            self.framebuffer_update_handler
                .on_framebuffer_update(frame, &framebuffer_update);

            for rectangle in framebuffer_update.rectangles {
                let header = rectangle.header;

                trace!(
                    encoding_id = %header.encoding_type,
                    width = header.width,
                    height = header.height,
                    x_position = header.x_position,
                    y_position = header.y_position,
                    "Processing rectangle"
                );

                let payload = self.ctx.encoding_set.unpack_payload(
                    header.encoding_type,
                    &rectangle.encoding_data,
                    &pixel_format,
                    header.width,
                    header.height,
                )?;

                if let Some(handler) = self.rectangle_handlers.get_mut(&header.encoding_type) {
                    handler
                        .handle(&mut self.ctx, header, payload, out)
                        .context("message handler")?;
                }
            }

            // Request next frame immediately unless continuous update mode is enabled.
            if !self.ctx.continuous_updates {
                self.framebuffer_update_handler
                    .request_update(self, out)
                    .context("framebuffer update request")?;

                self.ctx.framebuffer_ops.enqueue(FramebufferOp::Nop);
            }
        } else if let Some(handler) = self.message_handlers.get_mut(&message_type) {
            handler.handle(&mut self.ctx, frame, out).context("message handler")?;
        } else {
            // Typically unreachable because we generally don’t have access to frames that we don’t know the length of.
            warn!(message_type, "Unhandled message (probably a bug)");
        }

        Ok(MustPoll { _priv: () })
    }

    pub fn process_action<A>(
        &mut self,
        mut action: A,
        out: &mut WriteBuf,
        _token: ReadyToProcess,
    ) -> SessionResult<MustPoll>
    where
        A: SessionAction,
    {
        // Non-generic in a generic function pattern.
        // Reference: https://www.possiblerust.com/pattern/non-generic-inner-functions
        self.process_action_impl(&mut action, out)
            .map(|_| MustPoll { _priv: () })
    }

    pub(crate) fn process_action_impl(
        &mut self,
        action: &mut dyn SessionAction,
        out: &mut WriteBuf,
    ) -> SessionResult<()> {
        let type_id = action.type_id();
        if let Some(handler) = self.action_handlers.get_mut(&type_id) {
            handler.handle(&mut self.ctx, action, out)?;
        } else {
            warn!("Received an action for which no handler is registered (probably a bug)");
        }

        Ok(())
    }

    /// Pops the next session event
    ///
    /// A [`MustPoll`] type token is required, ensuring that events are only polled when ready.
    /// Indeed, session events may provide [Range] values which must be used to slice the last
    /// processed frame.
    ///
    /// It’s possible to circumvent this by popping the session event, copying the range,
    /// invalidating the frame and then using the span on the now invalid frame, or even
    /// simply by indexing another unrelated array.
    /// However, this can arguably be regarded as looking for troubles beyond what is reasonable
    /// to guard against. This API is trying to strike a good balance between misuse-resistance,
    /// ease of use and performance (e.g.: by using spans pointing to existing memory instead of
    /// copying and allocating).
    ///
    /// This approach was chosen to avoid lifetime problems. If [`SessionEvent`] was holding an
    /// actual slice borrowed from the frame, we would need to add a generic lifetime parameter
    /// bounded by the frame lifetime. However, the frame is only living for a short time while
    /// the event queue is intended to live for all the duration of the program (even though
    /// events should all be popped while the frame is still alive).
    ///
    /// [Range]: core::ops::Range
    pub fn pop_event(&mut self, _token: &MustPoll) -> Option<SessionEvent> {
        self.ctx.event_queue.inner.pop_front()
    }

    /// Terminates event polling, and returns a type token allowing processing of new inputs
    ///
    /// Any event unhandled at this point is dropped, ensuring there is no [Range] (or byte span)
    /// intended for slicing the soon-to-be-invalidated frame.
    ///
    /// [Range]: core::ops::Range
    pub fn poll_end(&mut self, _token: MustPoll) -> ReadyToProcess {
        self.ctx.event_queue.inner.clear();
        ReadyToProcess { _priv: () }
    }
}

/// Type token proving that the session is ready for processing a new frame
#[derive(Debug)]
pub struct ReadyToProcess {
    _priv: (),
}

/// Type token proving that session events must be handled as soon as possible
pub struct MustPoll {
    _priv: (),
}
