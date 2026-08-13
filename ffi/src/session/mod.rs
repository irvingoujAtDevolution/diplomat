pub mod action;
pub mod builder;
pub mod event;

#[diplomat::bridge]
pub mod ffi {

    use super::action::ffi::Action;
    use super::builder::ffi::MustPoll;
    use super::event::ffi::SessionEvent;
    use crate::core::write_buf::ffi::WriteBuf;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::graphics::frame_buffer::ffi::FrameBuffer;
    use crate::graphics::pointer_icon::ffi::PointerIcon;
    use crate::utils::ffi::{Bytes, OptionalUsize};
    use crate::{borrow, consume};

    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct Session(pub ironvnc::session::Session);

    impl Session {
        pub fn pop_event(&mut self, must_poll: &MustPoll) -> Result<Option<Box<SessionEvent>>, Box<IronVncError>> {
            let must_poll = borrow!(must_poll);
            let event = self
                .0
                .pop_event(must_poll)
                .map(|event| Box::new(SessionEvent(Some(event))));

            Ok(event)
        }

        #[diplomat::attr(auto, setter = "resolution_quality")]
        pub fn set_resolution_quality(&mut self, resolution_quality: ResolutionQuality) {
            self.0.ctx_mut().resolution_quality = resolution_quality.into();
        }

        pub fn poll_end(&mut self, must_poll: &mut MustPoll) -> Result<Box<ReadyToProcess>, Box<IronVncError>> {
            let must_poll = consume!(must_poll);
            Ok(Box::new(ReadyToProcess(Some(self.0.poll_end(must_poll)))))
        }

        pub fn find_frame_length(
            &self,
            src: &[u8],
            ready_to_process: &ReadyToProcess,
        ) -> Result<Box<OptionalUsize>, Box<IronVncError>> {
            let token = borrow!(ready_to_process);
            Ok(self
                .0
                .find_frame_length(src, token)
                .map(|opt| Box::new(OptionalUsize(opt)))?)
        }

        pub fn process_frame(
            &mut self,
            src: &[u8],
            out_buffer: &mut WriteBuf,
            ready_to_process: &mut ReadyToProcess,
        ) -> Result<Box<MustPoll>, Box<IronVncError>> {
            let ready_to_process = consume!(ready_to_process);

            let must_poll = self.0.process_frame(src, &mut out_buffer.0, ready_to_process)?;
            Ok(Box::new(MustPoll(Some(must_poll))))
        }

        pub fn process_action(
            &mut self,
            action: &mut Action,
            out_buffer: &mut WriteBuf,
            ready_to_process: &mut ReadyToProcess,
        ) -> Result<Box<MustPoll>, Box<IronVncError>> {
            let action = consume!(action);
            let token = consume!(ready_to_process);

            let out = &mut out_buffer.0;
            let must_poll = match action {
                super::action::ActionInner::SetDesktopSizeAction(action) => {
                    self.0.process_action(action, out, token)?
                }
                super::action::ActionInner::Key(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::PointerMoved(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::MouseButton(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::MouseWheel(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::TouchWheel(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::SetArdDisplay(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::SetArdServerScaling(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::ArdMagnify(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::ArdRotation(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::ArdPageSwipe(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::ArdLookup(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::ArdSessionVisibility(action) => {
                    self.0.process_action(action, out, token)?
                }
                super::action::ActionInner::ArdScrollWheel(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::CutText(action) => self.0.process_action(action, out, token)?,
                super::action::ActionInner::ArdAvcNewVideoPacket(action) => {
                    self.0.process_action(action, out, token)?
                }
                super::action::ActionInner::ArdAvcNewAudioPacket(action) => {
                    self.0.process_action(action, out, token)?
                }
            };

            Ok(Box::new(must_poll.into()))
        }

        pub fn decode_frame(
            &self,
            input: &mut [u8],
            ready_to_process: &ReadyToProcess,
        ) -> Result<Option<Box<Bytes>>, Box<IronVncError>> {
            let ready_to_process = borrow!(ready_to_process);

            let mut byte_mut = bytes::BytesMut::with_capacity(input.len());
            byte_mut.copy_from_slice(input);

            let find_frame_length_fn = |src: &[u8]| self.0.find_frame_length(src, ready_to_process);

            let frame = ironvnc::core::decode_frame(&mut byte_mut, find_frame_length_fn)?;
            Ok(frame.map(|frame| Box::new(Bytes(frame))))
        }

        #[diplomat::attr(auto, getter = "frame_buffer")]
        pub fn get_frame_buffer(&self) -> Box<FrameBuffer> {
            Box::new(FrameBuffer(self.0.ctx().framebuffer.clone()))
        }

        /// Returns a snapshot of the current remote pointer (cursor) sprite. The
        /// returned [`PointerIcon`] is an independent clone of the session's pointer
        /// state; subsequent server updates will not mutate it. Re-fetch after each
        /// [`crate::session::event::ffi::SessionEventEnum::PointerIconChanged`] event
        /// to pick up the new sprite.
        #[diplomat::attr(auto, getter = "pointer_icon")]
        pub fn get_pointer_icon(&self) -> Box<PointerIcon> {
            Box::new(PointerIcon(self.0.ctx().pointer_icon.clone()))
        }

        /// Copies a rectangular region of the framebuffer straight into the
        /// caller-supplied byte slice, in packed `BGRA8` layout: each pixel is four
        /// bytes (`B, G, R, A=0xFF`), row-major, top-left first. Intended for native
        /// render paths that consume BGRA directly (Metal `bgra8Unorm`, Avalonia
        /// `WriteableBitmap`, Core Graphics) and so avoid a per-frame R/B swap.
        ///
        /// A zero-area region (`width == 0` or `height == 0`) is a no-op that returns
        /// `Ok(())` without touching `out`.
        ///
        /// Returns `OutOfBounds` when the requested region (`x..x+width`,
        /// `y..y+height`) falls outside the framebuffer, or when `x+width` /
        /// `y+height` would overflow `usize`.
        ///
        /// Returns `BufferTooSmall` when `out.len() < width * height * 4`.
        ///
        /// The unused tail of a larger `out` is left untouched.
        pub fn copy_sub_image_bgra(
            &self,
            x: usize,
            y: usize,
            width: usize,
            height: usize,
            out: &mut [u8],
        ) -> Result<(), Box<IronVncError>> {
            // Zero-area requests are a no-op. Important: `ImgRef::sub_image` panics
            // with a null stride when width is zero, so we must reject before reaching
            // it.
            if width == 0 || height == 0 {
                return Ok(());
            }

            let framebuffer = &self.0.ctx().framebuffer;

            // The BGRA promise below holds only because the FFI builder pins the session layout;
            // a raw native-byte copy of an Rgba framebuffer would silently swap R and B.
            debug_assert_eq!(
                framebuffer.layout(),
                ironvnc::graphics::PixelLayout::Bgra,
                "copy_sub_image_bgra requires a BGRA framebuffer",
            );

            // The destination must hold width * height * 4 bytes; checked here so the caller gets a
            // precise BufferTooSmall. The region bounds (including the MAX_REGION guard) are
            // validated by copy_sub_image, so a failure from it here can only mean an out-of-bounds
            // region.
            let required = width
                .checked_mul(height)
                .and_then(|p| p.checked_mul(4))
                .ok_or(IronVncErrorKind::BufferTooSmall)?;
            if out.len() < required {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }

            framebuffer
                .copy_sub_image(x, y, width, height, out)
                .map_err(|_| IronVncErrorKind::OutOfBounds)?;
            Ok(())
        }

        #[diplomat::attr(auto, getter = "displays")]
        pub fn get_displays(&self) -> Box<Displays> {
            Box::new(Displays(self.0.ctx().displays.clone().into_iter().collect()))
        }
    }

    #[diplomat::opaque_mut]
    pub struct ReadyToProcess(pub Option<ironvnc::session::ReadyToProcess>);

    impl ReadyToProcess {
        pub fn is_consumed(&self) -> bool {
            self.0.is_none()
        }
    }

    #[diplomat::opaque_mut]
    pub struct Displays(Vec<(u32, ironvnc::session::DisplayCtx)>);

    impl Displays {
        pub fn next(&mut self) -> Option<Box<DisplayCtxWithId>> {
            self.0
                .pop()
                .map(|(id, display_ctx)| Box::new(DisplayCtxWithId { id, display_ctx }))
        }
    }

    #[diplomat::opaque]
    pub struct DisplayCtxWithId {
        id: u32,
        display_ctx: ironvnc::session::DisplayCtx,
    }

    impl DisplayCtxWithId {
        #[diplomat::attr(auto, getter = "id")]
        pub fn get_id(&self) -> u32 {
            self.id
        }

        #[diplomat::attr(auto, getter = "width")]
        pub fn get_width(&self) -> usize {
            self.display_ctx.width
        }

        #[diplomat::attr(auto, getter = "height")]
        pub fn get_height(&self) -> usize {
            self.display_ctx.height
        }

        #[diplomat::attr(auto, getter = "scale_factor")]
        pub fn get_scale_factor(&self) -> f64 {
            self.display_ctx.scale_factor
        }
    }

    #[diplomat::enum_convert(ironvnc::session::ResolutionQuality)]
    pub enum ResolutionQuality {
        Low,
        High,
    }
}
