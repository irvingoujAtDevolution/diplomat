use alloc::boxed::Box;
use core::any::{Any, TypeId};

use ironvnc_core::{EncodingId, RectangleHeader, WriteBuf};
use ironvnc_rfc6143_pdu::server::FramebufferUpdate;

use crate::{Session, SessionCtx, SessionResult};

pub type ShutdownHandler = Box<dyn FnOnce(&mut WriteBuf) -> SessionResult<()>>;

pub trait MessageHandler {
    /// Returns the message type this handler is interested into
    fn interest(&self) -> u8;

    fn find_frame_length(&self, ctx: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error>;

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()>;
}

pub trait RectangleHandler: Any {
    fn interest(&self) -> EncodingId;

    fn handle(
        &mut self,
        ctx: &mut SessionCtx,
        header: RectangleHeader,
        payload: &[u8],
        out: &mut WriteBuf,
    ) -> SessionResult<()>;
}

/// Marker trait for actions
///
/// The purpose it mostly to avoid minor mistakes such as using a different type with a similar name.
pub trait SessionAction: Any {}

pub trait ActionHandler {
    fn interest(&self) -> TypeId;

    /// Handle the action
    ///
    /// `action` is an "interaction event", typically input from the end user (e.g.: keyboard input, etc).
    fn handle(&mut self, ctx: &mut SessionCtx, action: &mut dyn SessionAction, out: &mut WriteBuf)
    -> SessionResult<()>;
}

pub trait FramebufferUpdateHandler {
    fn request_update(&self, session: &Session, out: &mut WriteBuf) -> Result<usize, ironvnc_core::Error>;

    fn on_framebuffer_update(&mut self, bytes: &[u8], update: &FramebufferUpdate<'_>) {
        // Suppress "unused" warnings.
        let _ = (bytes, update);
    }
}

pub(crate) use self::helpers::IntoBox;
pub use self::helpers::{make_action_handler, make_message_handler, make_rectangle_handler};

// Implementation details for handler makers and trait implementations.
// It’s a bit complicated, with many generics, but user of the API don’t have to care about all that.
mod helpers {
    use alloc::boxed::Box;

    use ironvnc_core::{Decode, Encoding, FindLength, TypeTag};
    use ironvnc_graphics::{PixelsDecoder, Region};

    use super::{
        ActionHandler, Any, EncodingId, FramebufferUpdateHandler, MessageHandler, RectangleHandler, RectangleHeader,
        SessionAction, SessionCtx, SessionResult, TypeId, WriteBuf,
    };
    use crate::SessionEvent;

    // -- AutoBox helper -- //

    // pub-in-priv
    pub trait IntoBox<T: ?Sized>: 'static {
        fn into_box(self) -> Box<T>;
    }

    impl IntoBox<dyn MessageHandler> for Box<dyn MessageHandler> {
        #[inline]
        fn into_box(self) -> Box<dyn MessageHandler> {
            self
        }
    }

    impl<T: MessageHandler + 'static> IntoBox<dyn MessageHandler> for T {
        #[inline]
        fn into_box(self) -> Box<dyn MessageHandler> {
            Box::new(self)
        }
    }

    impl IntoBox<dyn RectangleHandler> for Box<dyn RectangleHandler> {
        #[inline]
        fn into_box(self) -> Box<dyn RectangleHandler> {
            self
        }
    }

    impl<T: RectangleHandler + 'static> IntoBox<dyn RectangleHandler> for T {
        #[inline]
        fn into_box(self) -> Box<dyn RectangleHandler> {
            Box::new(self)
        }
    }

    impl IntoBox<dyn ActionHandler> for Box<dyn ActionHandler> {
        #[inline]
        fn into_box(self) -> Box<dyn ActionHandler> {
            self
        }
    }

    impl<T: ActionHandler + 'static> IntoBox<dyn ActionHandler> for T {
        #[inline]
        fn into_box(self) -> Box<dyn ActionHandler> {
            Box::new(self)
        }
    }

    impl<T: FramebufferUpdateHandler + 'static> IntoBox<dyn FramebufferUpdateHandler> for T {
        #[inline]
        fn into_box(self) -> Box<dyn FramebufferUpdateHandler> {
            Box::new(self)
        }
    }

    // -- Marker types -- //

    // pub-in-priv
    pub struct ArgsCtxOut;
    // pub-in-priv
    pub struct ArgsOut;
    // pub-in-priv
    pub struct ArgsCtx;
    // pub-in-priv
    pub struct ArgsNone;

    // pub-in-priv
    pub struct ExternallyTaggedEncoding;
    // pub-in-priv
    pub struct PseudoEncoding;
    // pub-in-priv
    pub struct GenuineEncoding;

    // --- MessageHandler --- //

    // pub-in-priv trait
    // `M` will take `WithAll`, `NoCtx`, etc; and its purpose is to avoid "conflicting implementations" errors
    pub trait StaticMessageHandler<T, Marker> {
        /// Returns the message type this handler is interested into
        fn interest(&self) -> u8;

        fn find_frame_length(&self, ctx: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error>;

        fn handle(&mut self, ctx: &mut SessionCtx, message: T, out: &mut WriteBuf) -> SessionResult<()>;
    }

    impl<F, T> StaticMessageHandler<T, ArgsCtxOut> for F
    where
        F: FnMut(T, &mut SessionCtx, &mut WriteBuf) -> SessionResult<()>,
        T: FindLength + TypeTag,
    {
        #[inline]
        fn interest(&self) -> u8 {
            T::MESSAGE_TYPE
        }

        #[inline]
        fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
            T::find_frame_length(bytes)
        }

        #[inline]
        fn handle(&mut self, ctx: &mut SessionCtx, message: T, out: &mut WriteBuf) -> SessionResult<()> {
            self(message, ctx, out)
        }
    }

    impl<F, T> StaticMessageHandler<T, ArgsOut> for F
    where
        F: FnMut(T, &mut WriteBuf) -> SessionResult<()>,
        T: FindLength + TypeTag,
    {
        #[inline]
        fn interest(&self) -> u8 {
            T::MESSAGE_TYPE
        }

        #[inline]
        fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
            T::find_frame_length(bytes)
        }

        #[inline]
        fn handle(&mut self, _: &mut SessionCtx, message: T, out: &mut WriteBuf) -> SessionResult<()> {
            self(message, out)
        }
    }

    impl<F, T> StaticMessageHandler<T, ArgsCtx> for F
    where
        F: FnMut(T, &mut SessionCtx) -> SessionResult<()>,
        T: FindLength + TypeTag,
    {
        #[inline]
        fn interest(&self) -> u8 {
            T::MESSAGE_TYPE
        }

        #[inline]
        fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
            T::find_frame_length(bytes)
        }

        #[inline]
        fn handle(&mut self, ctx: &mut SessionCtx, message: T, _: &mut WriteBuf) -> SessionResult<()> {
            self(message, ctx)
        }
    }

    impl<F, T> StaticMessageHandler<T, ArgsNone> for F
    where
        F: FnMut(T) -> SessionResult<()>,
        T: FindLength + TypeTag,
    {
        #[inline]
        fn interest(&self) -> u8 {
            T::MESSAGE_TYPE
        }

        #[inline]
        fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
            T::find_frame_length(bytes)
        }

        #[inline]
        fn handle(&mut self, _: &mut SessionCtx, message: T, _: &mut WriteBuf) -> SessionResult<()> {
            self(message)
        }
    }

    /// Constructs a [`MessageHandler`] from an [`FnMut`]
    pub fn make_message_handler<H, T, Marker>(handler: H) -> impl MessageHandler
    where
        H: StaticMessageHandler<T, Marker>,
        T: FindLength + TypeTag + for<'de> Decode<'de>,
    {
        struct Inner<InnerH, InnerT, InnerMarker> {
            inner: InnerH,
            _action: core::marker::PhantomData<(InnerT, InnerMarker)>,
        }

        impl<InnerH, InnerT, InnerMarker> MessageHandler for Inner<InnerH, InnerT, InnerMarker>
        where
            InnerH: StaticMessageHandler<InnerT, InnerMarker>,
            InnerT: FindLength + TypeTag + for<'de> Decode<'de>,
        {
            #[inline]
            fn interest(&self) -> u8 {
                self.inner.interest()
            }

            #[inline]
            fn find_frame_length(&self, ctx: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
                self.inner.find_frame_length(ctx, bytes)
            }

            #[inline]
            fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], out: &mut WriteBuf) -> SessionResult<()> {
                let message = InnerT::decode(frame)?;
                self.inner.handle(ctx, message, out)
            }
        }

        Inner {
            inner: handler,
            _action: core::marker::PhantomData,
        }
    }

    // --- RectangleHandler --- //

    // RectangleHandler blanket implementation for type implementing PixelsDecoder
    // NOTE(@CBenoit): is it worth to keep the PixelsDecoder trait around? To consider.
    impl<T> RectangleHandler for (EncodingId, T)
    where
        T: PixelsDecoder + 'static,
    {
        fn interest(&self) -> EncodingId {
            self.0
        }

        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            _: &mut WriteBuf,
        ) -> SessionResult<()> {
            let region = Region {
                left: usize::from(header.x_position),
                top: usize::from(header.y_position),
                width: usize::from(header.width),
                height: usize::from(header.height),
            };

            self.1.decode(payload, region, &mut ctx.framebuffer)?;

            ctx.event_queue.enqueue(SessionEvent::FramebufferUpdated {
                top: header.y_position,
                left: header.x_position,
                width: header.width,
                height: header.height,
            });

            Ok(())
        }
    }

    // pub-in-priv trait
    pub trait StaticRectangleHandler<E, Marker1, Marker2> {
        /// Returns the message type this handler is interested into
        fn interest(&self) -> EncodingId;

        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            out: &mut WriteBuf,
        ) -> SessionResult<()>;
    }

    impl<F, E> StaticRectangleHandler<E, ArgsCtxOut, GenuineEncoding> for F
    where
        F: FnMut(E, &mut SessionCtx, RectangleHeader, &[u8], &mut WriteBuf) -> SessionResult<()>,
        E: Encoding + Default,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            out: &mut WriteBuf,
        ) -> SessionResult<()> {
            self(E::default(), ctx, header, payload, out)
        }
    }

    impl<F, E> StaticRectangleHandler<E, ArgsOut, GenuineEncoding> for F
    where
        F: FnMut(E, RectangleHeader, &[u8], &mut WriteBuf) -> SessionResult<()>,
        E: Encoding + Default,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            _: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            out: &mut WriteBuf,
        ) -> SessionResult<()> {
            self(E::default(), header, payload, out)
        }
    }

    impl<F, E> StaticRectangleHandler<E, ArgsCtx, GenuineEncoding> for F
    where
        F: FnMut(E, &mut SessionCtx, RectangleHeader, &[u8]) -> SessionResult<()>,
        E: Encoding + Default,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            _: &mut WriteBuf,
        ) -> SessionResult<()> {
            self(E::default(), ctx, header, payload)
        }
    }

    impl<F, E> StaticRectangleHandler<E, ArgsNone, GenuineEncoding> for F
    where
        F: FnMut(E, RectangleHeader, &[u8]) -> SessionResult<()>,
        E: Encoding + Default,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            _: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            _: &mut WriteBuf,
        ) -> SessionResult<()> {
            self(E::default(), header, payload)
        }
    }

    impl<F, E> StaticRectangleHandler<E, ArgsCtxOut, PseudoEncoding> for F
    where
        F: FnMut(E, &mut SessionCtx, RectangleHeader, &mut WriteBuf) -> SessionResult<()>,
        E: Encoding + for<'de> Decode<'de>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            out: &mut WriteBuf,
        ) -> SessionResult<()> {
            let decoded = E::decode(payload)?;
            self(decoded, ctx, header, out)
        }
    }

    impl<F, E> StaticRectangleHandler<E, ArgsOut, PseudoEncoding> for F
    where
        F: FnMut(E, RectangleHeader, &mut WriteBuf) -> SessionResult<()>,
        E: Encoding + for<'de> Decode<'de>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            _: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            out: &mut WriteBuf,
        ) -> SessionResult<()> {
            let decoded = E::decode(payload)?;
            self(decoded, header, out)
        }
    }

    impl<F, E> StaticRectangleHandler<E, ArgsCtx, PseudoEncoding> for F
    where
        F: FnMut(E, &mut SessionCtx, RectangleHeader) -> SessionResult<()>,
        E: Encoding + for<'de> Decode<'de>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            _: &mut WriteBuf,
        ) -> SessionResult<()> {
            let decoded = E::decode(payload)?;
            self(decoded, ctx, header)
        }
    }

    impl<F, E> StaticRectangleHandler<E, ArgsNone, PseudoEncoding> for F
    where
        F: FnMut(E, RectangleHeader) -> SessionResult<()>,
        E: Encoding + for<'de> Decode<'de>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            E::ID
        }

        #[inline]
        fn handle(
            &mut self,
            _: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            _: &mut WriteBuf,
        ) -> SessionResult<()> {
            let decoded = E::decode(payload)?;
            self(decoded, header)
        }
    }

    impl<F> StaticRectangleHandler<(), ArgsCtxOut, ExternallyTaggedEncoding> for (EncodingId, F)
    where
        F: FnMut(&mut SessionCtx, RectangleHeader, &[u8], &mut WriteBuf) -> SessionResult<()>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            self.0
        }

        #[inline]
        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            out: &mut WriteBuf,
        ) -> SessionResult<()> {
            (self.1)(ctx, header, payload, out)
        }
    }

    impl<F> StaticRectangleHandler<(), ArgsOut, ExternallyTaggedEncoding> for (EncodingId, F)
    where
        F: FnMut(RectangleHeader, &[u8], &mut WriteBuf) -> SessionResult<()>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            self.0
        }

        #[inline]
        fn handle(
            &mut self,
            _: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            out: &mut WriteBuf,
        ) -> SessionResult<()> {
            (self.1)(header, payload, out)
        }
    }

    impl<F> StaticRectangleHandler<(), ArgsCtx, ExternallyTaggedEncoding> for (EncodingId, F)
    where
        F: FnMut(&mut SessionCtx, RectangleHeader, &[u8]) -> SessionResult<()>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            self.0
        }

        #[inline]
        fn handle(
            &mut self,
            ctx: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            _: &mut WriteBuf,
        ) -> SessionResult<()> {
            (self.1)(ctx, header, payload)
        }
    }

    impl<F> StaticRectangleHandler<(), ArgsNone, ExternallyTaggedEncoding> for (EncodingId, F)
    where
        F: FnMut(RectangleHeader, &[u8]) -> SessionResult<()>,
    {
        #[inline]
        fn interest(&self) -> EncodingId {
            self.0
        }

        #[inline]
        fn handle(
            &mut self,
            _: &mut SessionCtx,
            header: RectangleHeader,
            payload: &[u8],
            _: &mut WriteBuf,
        ) -> SessionResult<()> {
            (self.1)(header, payload)
        }
    }

    /// Constructs a [`RectangleHandler`] from an [`FnMut`]
    ///
    /// Note that when using a type implementing [`Encoding`] as a type marker, you must ensure that this
    /// type also implements [`Default`].
    pub fn make_rectangle_handler<H, E: 'static, Marker1: 'static, Marker2: 'static>(
        handler: H,
    ) -> impl RectangleHandler
    where
        H: StaticRectangleHandler<E, Marker1, Marker2> + 'static,
    {
        struct Inner<InnerH, InnerE, InnerMarker1, InnerMarker2> {
            inner: InnerH,
            _action: core::marker::PhantomData<(InnerE, InnerMarker1, InnerMarker2)>,
        }

        impl<InnerH, InnerE: 'static, InnerMarker1: 'static, InnerMarker2: 'static> RectangleHandler
            for Inner<InnerH, InnerE, InnerMarker1, InnerMarker2>
        where
            InnerH: StaticRectangleHandler<InnerE, InnerMarker1, InnerMarker2> + 'static,
        {
            #[inline]
            fn interest(&self) -> EncodingId {
                self.inner.interest()
            }

            #[inline]
            fn handle(
                &mut self,
                ctx: &mut SessionCtx,
                header: RectangleHeader,
                payload: &[u8],
                out: &mut WriteBuf,
            ) -> SessionResult<()> {
                self.inner.handle(ctx, header, payload, out)
            }
        }

        Inner {
            inner: handler,
            _action: core::marker::PhantomData,
        }
    }

    // --- ActionHandler --- //

    // pub-in-priv trait
    // `M` will be either `WithoutContext` or `WithContext`, its purpose is to avoid "conflicting implementations" errors
    pub trait StaticActionHandler<T: SessionAction, Marker> {
        fn interest(&self) -> TypeId;

        /// Handle the action
        ///
        /// `action` is an "interaction event", typically input from the end user (e.g.: keyboard input, etc).
        fn handle(&mut self, ctx: &mut SessionCtx, action: T, out: &mut WriteBuf) -> SessionResult<()>;
    }

    impl<F, T> StaticActionHandler<T, ArgsCtxOut> for F
    where
        F: FnMut(T, &mut SessionCtx, &mut WriteBuf) -> SessionResult<()>,
        T: SessionAction + 'static,
    {
        #[inline]
        fn interest(&self) -> TypeId {
            TypeId::of::<T>()
        }

        #[inline]
        fn handle(&mut self, ctx: &mut SessionCtx, action: T, out: &mut WriteBuf) -> SessionResult<()> {
            self(action, ctx, out)
        }
    }

    impl<F, T> StaticActionHandler<T, ArgsOut> for F
    where
        F: FnMut(T, &mut WriteBuf) -> SessionResult<()>,
        T: SessionAction + 'static,
    {
        #[inline]
        fn interest(&self) -> TypeId {
            TypeId::of::<T>()
        }

        #[inline]
        fn handle(&mut self, _: &mut SessionCtx, action: T, out: &mut WriteBuf) -> SessionResult<()> {
            self(action, out)
        }
    }

    impl<F, T> StaticActionHandler<T, ArgsCtx> for F
    where
        F: FnMut(T, &mut SessionCtx) -> SessionResult<()>,
        T: SessionAction + 'static,
    {
        #[inline]
        fn interest(&self) -> TypeId {
            TypeId::of::<T>()
        }

        #[inline]
        fn handle(&mut self, ctx: &mut SessionCtx, action: T, _: &mut WriteBuf) -> SessionResult<()> {
            self(action, ctx)
        }
    }

    impl<F, T> StaticActionHandler<T, ArgsNone> for F
    where
        F: FnMut(T) -> SessionResult<()>,
        T: SessionAction + 'static,
    {
        #[inline]
        fn interest(&self) -> TypeId {
            TypeId::of::<T>()
        }

        #[inline]
        fn handle(&mut self, _: &mut SessionCtx, action: T, _: &mut WriteBuf) -> SessionResult<()> {
            self(action)
        }
    }

    /// Constructs an [`ActionHandler`] from an [`FnMut`]
    ///
    /// This helper is for conveniently building action handlers from functions taking a concrete action type.
    /// However, this requires the action to be cloned, as such, it’s not recommended to use this helper for
    /// frequent actions which are expensive to clone.
    /// That being said, typical actions are small structs, and the compiler is able to optimize out the copy completely.
    pub fn make_action_handler<H, T, Marker>(handler: H) -> impl ActionHandler
    where
        H: StaticActionHandler<T, Marker>,
        T: SessionAction + Clone + 'static,
    {
        struct HandlerImpl<InnerH, InnerT, InnerMarker> {
            inner: InnerH,
            _action: core::marker::PhantomData<(InnerT, InnerMarker)>,
        }

        impl<InnerH, InnerT, InnerMarker> ActionHandler for HandlerImpl<InnerH, InnerT, InnerMarker>
        where
            InnerH: StaticActionHandler<InnerT, InnerMarker>,
            InnerT: SessionAction + Clone + 'static,
        {
            #[inline]
            fn interest(&self) -> TypeId {
                self.inner.interest()
            }

            #[inline]
            fn handle(
                &mut self,
                ctx: &mut SessionCtx,
                action: &mut dyn SessionAction,
                out: &mut WriteBuf,
            ) -> SessionResult<()> {
                let action: &dyn Any = action;
                let action: &InnerT = action
                    .downcast_ref()
                    .expect("action handler called with the wrong type");
                self.inner.handle(ctx, action.clone(), out)
            }
        }

        HandlerImpl {
            inner: handler,
            _action: core::marker::PhantomData,
        }
    }
}
