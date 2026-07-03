use alloc::boxed::Box;
use alloc::vec::Vec;

use anyhow::Context as _;
use ironvnc_core::{Encode as _, EncodingId, EncodingSet, PixelFormat, RectangleHeader, WriteBuf, cast_int};
use ironvnc_rfc6143_pdu::client::{FramebufferUpdateRequest, SetEncodings, SetPixelFormat};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;
use tracing::{debug, info};

use crate::desktop_size::DesktopSize;
use crate::{
    ActionHandler, FramebufferOp, MessageHandler, MustPoll, PixelLayout, RectangleHandler, ResolutionQuality, Session,
    SessionAction, SessionCallback, SessionCtx, SessionEvent, SessionResult, SetDesktopSizeAction,
    make_rectangle_handler,
};

type EncodingFilterFn = Box<dyn FnMut(EncodingId) -> bool>;

pub struct SessionBuilder {
    session: Session,
    message_handlers: Vec<Box<dyn MessageHandler>>,
    rectangle_handlers: Vec<Box<dyn RectangleHandler>>,
    action_handlers: Vec<Box<dyn ActionHandler>>,
    setup_actions: Vec<Box<dyn SessionAction>>,
    presets: Vec<Box<dyn SessionPreset>>,
    desktop_size: Option<(DesktopSize, u32)>,
    encoding_filter: EncodingFilterFn,
    source_pixel_format: Option<PixelFormat>,
    must_poll: MustPoll,
}

impl SessionBuilder {
    pub fn new(server_init: Box<dyn ServerInit>, layout: PixelLayout) -> Self {
        let default_encoding_set = Box::new(ironvnc_rfc6143_pdu::encoding::Raw);
        let (session, must_poll) = Session::new(default_encoding_set, server_init, layout);

        Self {
            session,
            message_handlers: Vec::new(),
            rectangle_handlers: Vec::new(),
            action_handlers: Vec::new(),
            setup_actions: Vec::new(),
            presets: Vec::new(),
            desktop_size: None,
            encoding_filter: default_encoding_filter(),
            source_pixel_format: None,
            must_poll,
        }
    }

    /// Specify the [`EncodingSet`] for the session.
    ///
    /// The [`SetEncodings`] message will be sent using this.
    /// The order in which the encodings are sent is relying on the [`EncodingSet`] implementation.
    /// This is important because this is used by server as a hint when choosing the encoding to use
    /// for the framebuffer update rectangles.
    ///
    /// See also [`with_encoding_filter`](Self::with_encoding_filter) for filtering out encodings conditionally.
    #[must_use]
    pub fn with_encoding_set<T: EncodingSet + 'static>(mut self, encoding_set: T) -> Self {
        self.session.ctx_mut().encoding_set = Box::new(encoding_set);
        self
    }

    /// Specify the filter for determining which encoding should be sent.
    #[must_use]
    pub fn with_encoding_filter<F>(mut self, filter: F) -> Self
    where
        F: FnMut(EncodingId) -> bool + 'static,
    {
        self.encoding_filter = Box::new(filter);
        self
    }

    /// Registers an ad-hoc message handler, to be applied after presets
    #[must_use]
    pub fn with_message_handler<T: MessageHandler + 'static>(mut self, handler: T) -> Self {
        self.add_message_handler(handler);
        self
    }
    /// Registers an ad-hoc message handler, to be applied after presets
    pub fn add_message_handler<T: MessageHandler + 'static>(&mut self, handler: T) {
        self.message_handlers.push(Box::new(handler));
    }

    /// Registers an ad-hoc rectangle handler, to be applied after presets
    #[must_use]
    pub fn with_rectangle_handler<T: RectangleHandler + 'static>(mut self, handler: T) -> Self {
        self.add_rectangle_handler(handler);
        self
    }
    /// Registers an ad-hoc rectangle handler, to be applied after presets
    pub fn add_rectangle_handler<T: RectangleHandler + 'static>(&mut self, handler: T) {
        self.rectangle_handlers.push(Box::new(handler));
    }

    /// Registers an ad-hoc action handler, to be applied after presets
    #[must_use]
    pub fn with_action_handler<T: ActionHandler + 'static>(mut self, handler: T) -> Self {
        self.add_action_handler(handler);
        self
    }
    /// Registers an ad-hoc action handler, to be applied after presets
    pub fn add_action_handler<T: ActionHandler + 'static>(&mut self, handler: T) {
        self.action_handlers.push(Box::new(handler));
    }

    #[must_use]
    pub fn with_preset<T: SessionPreset + 'static>(mut self, preset: T) -> Self {
        self.add_preset(preset);
        self
    }

    pub fn add_preset<T: SessionPreset + 'static>(&mut self, preset: T) {
        self.presets.push(Box::new(preset));
    }

    #[must_use]
    pub fn with_desktop_size(mut self, desktop_size: DesktopSize, flags: u32) -> Self {
        self.set_desktop_size(desktop_size, flags);
        self
    }

    pub fn set_desktop_size(&mut self, desktop_size: DesktopSize, flags: u32) {
        self.desktop_size = Some((desktop_size, flags));
    }

    #[must_use]
    pub fn with_source_pixel_format(mut self, source_pixel_format: PixelFormat) -> Self {
        self.set_source_pixel_format(source_pixel_format);
        self
    }

    pub fn set_source_pixel_format(&mut self, source_pixel_format: PixelFormat) {
        self.source_pixel_format = Some(source_pixel_format);
        self.session.ctx_mut().current_display_mut().pixel_format = source_pixel_format;
    }

    #[must_use]
    pub fn with_resolution_quality(mut self, resolution_quality: ResolutionQuality) -> Self {
        self.set_resolution_quality(resolution_quality);
        self
    }

    pub fn set_resolution_quality(&mut self, resolution_quality: ResolutionQuality) {
        self.session.ctx_mut().resolution_quality = resolution_quality;
    }

    pub fn add_setup_action<T: SessionAction + 'static>(&mut self, action: T) {
        self.setup_actions.push(Box::new(action));
    }

    #[must_use]
    pub fn with_setup_action<T: SessionAction + 'static>(mut self, action: T) -> Self {
        self.add_setup_action(action);
        self
    }

    /// Builds the session and return a frame lock token type
    ///
    /// The frame lock token type ensure that any event which may have been enqueued by the presets is pumped prior to
    /// processing any message from the server.
    pub fn build(mut self) -> SessionResult<(Session, MustPoll)> {
        let mut session = self.session;

        self.presets
            .iter_mut()
            .for_each(|preset| preset.pre_apply(&mut session));

        defer_encoding_advertising(&mut session, self.encoding_filter);

        // Set the pixel format before sending the initial framebuffer update request.
        if let Some(source_pixel_format) = self.source_pixel_format {
            defer_request_pixel_format(&mut session, source_pixel_format);
        }

        defer_request_initial_framebuffer_update(&mut session);

        self.presets
            .iter_mut()
            .try_for_each(|preset| preset.apply(&mut session))
            .context("failed to apply presets to session")?;

        self.presets
            .iter_mut()
            .for_each(|preset| preset.post_apply(&mut session));

        self.message_handlers.into_iter().for_each(|handler| {
            session.register_message_handler(handler);
        });

        self.rectangle_handlers.into_iter().for_each(|handler| {
            session.register_rectangle_handler(handler);
        });

        self.action_handlers.into_iter().for_each(|handler| {
            session.register_action_handler(handler);
        });

        if let Some((desktop_size, flags)) = self.desktop_size {
            defer_configuring_desktop_size(&mut session, desktop_size, flags);
        }

        self.setup_actions
            .into_iter()
            .for_each(|action| process_setup_action(&mut session, action));

        Ok((session, self.must_poll))
    }
}

pub trait SessionPreset {
    /// Apply before regular apply step
    fn pre_apply(&mut self, session: &mut Session) {
        let _ = session;
    }

    /// Regular apply step
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        let _ = session;

        Ok(())
    }

    /// Apply after regular apply step
    fn post_apply(&mut self, session: &mut Session) {
        let _ = session;
    }
}

impl<F> SessionPreset for F
where
    F: FnMut(&mut Session) -> SessionResult<()>,
{
    fn apply(&mut self, session: &mut Session) -> SessionResult<()> {
        self(session)?;

        Ok(())
    }
}

fn default_encoding_filter() -> EncodingFilterFn {
    // Do not filter out anything.
    Box::new(|_| true)
}

fn defer_encoding_advertising(session: &mut Session, encoding_filter: EncodingFilterFn) {
    // Advertise supported encodings.
    session
        .ctx_mut()
        .event_queue
        .enqueue(SessionEvent::Callback(SessionCallback::new(
            |session: &mut Session, out: &mut WriteBuf| {
                let mut encoding_filter = encoding_filter;

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#setencodings
                // The order of the encoding types given in
                // this message is a hint by the client as to its preference (the
                // first encoding specified being most preferred).
                let encodings: Vec<EncodingId> = session
                    .ctx()
                    .encoding_set
                    .values()
                    .iter()
                    .copied()
                    .filter(|id| encoding_filter(*id))
                    .collect();

                info!(?encodings, "Advertise encodings");

                SetEncodings { encodings }.encode_buf(out)?;

                Ok(())
            },
        )));
}

fn defer_request_pixel_format(session: &mut Session, pixel_format: PixelFormat) {
    session
        .ctx_mut()
        .event_queue
        .enqueue(SessionEvent::Callback(SessionCallback::new(
            move |_: &mut Session, out: &mut WriteBuf| {
                debug!(?pixel_format, "Request new pixel format");

                SetPixelFormat { pixel_format }.encode_buf(out)?;

                Ok(())
            },
        )))
}

fn defer_request_initial_framebuffer_update(session: &mut Session) {
    session
        .ctx_mut()
        .event_queue
        .enqueue(SessionEvent::Callback(SessionCallback::new(
            |session: &mut Session, out: &mut WriteBuf| {
                // Send the initial framebuffer update request with incremental set to false.
                FramebufferUpdateRequest {
                    incremental: false,
                    x_position: 0,
                    y_position: 0,
                    width: cast_int!(session.ctx().framebuffer.width(), "Framebuffer", "width")?,
                    height: cast_int!(session.ctx().framebuffer.height(), "Framebuffer", "height")?,
                }
                .encode_buf(out)?;

                // Ensure the framebuffer doesn’t get resized on the next framebuffer update message.
                session.ctx_mut().framebuffer_ops.enqueue(FramebufferOp::Nop);

                Ok(())
            },
        )));
}

fn defer_configuring_desktop_size(session: &mut Session, desktop_size: DesktopSize, flags: u32) {
    if let Some(original_handler) = session.unregister_rectangle_handler(EncodingId::EXTENDED_DESKTOP_SIZE) {
        let decorator = make_on_extended_desktop_size_decorator(original_handler, desktop_size, flags);
        session.register_rectangle_handler(make_rectangle_handler((EncodingId::EXTENDED_DESKTOP_SIZE, decorator)));
    }

    fn make_on_extended_desktop_size_decorator(
        original_handler: Box<dyn RectangleHandler>,
        DesktopSize { width, height }: DesktopSize,
        flags: u32,
    ) -> impl FnMut(&mut SessionCtx, RectangleHeader, &[u8], &mut WriteBuf) -> SessionResult<()> {
        // Move the original handler into an "Option" memory slot so that we can transfer the ownership later.
        let mut original_handler_slot = Some(original_handler);

        move |ctx: &mut SessionCtx, header: RectangleHeader, payload: &[u8], out: &mut WriteBuf| -> SessionResult<()> {
            // Take ownership of the original handler.
            let mut original_handler = original_handler_slot
                .take()
                .expect("ExtendedDesktopSize handler decorator called only once");

            // Delegate to the original handler.
            original_handler.handle(ctx, header, payload, out)?;

            ctx.event_queue.enqueue(SessionEvent::Callback(SessionCallback::new(
                move |session: &mut Session, out: &mut WriteBuf| {
                    // Request a Preset to request desktop size configuration on the remote system.
                    session.process_action_impl(&mut SetDesktopSizeAction { width, height, flags }, out)?;

                    // We want to request desktop size only once. Set back the original handler.
                    session.register_rectangle_handler(original_handler);

                    Ok(())
                },
            )));

            Ok(())
        }
    }
}

fn process_setup_action(session: &mut Session, mut action: Box<dyn SessionAction>) {
    session
        .ctx_mut()
        .event_queue
        .enqueue(SessionEvent::Callback(SessionCallback::new(
            move |session: &mut Session, out: &mut WriteBuf| {
                session.process_action_impl(action.as_mut(), out)?;

                Ok(())
            },
        )));
}
