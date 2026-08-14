#[diplomat::bridge]
pub mod ffi {
    use core::any::TypeId;
    use core::fmt::Write as _;

    use diplomat_runtime::DiplomatWrite;

    use crate::core::write_buf::ffi::WriteBuf;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    use crate::session::ffi::Session;
    use crate::{borrow, consume};

    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct SessionEvent(pub Option<ironvnc::session::SessionEvent>);

    pub enum SessionEventEnum {
        FramebufferSetResizing,
        FramebufferResized,
        FramebufferUpdated,
        PointerIconRestored,
        PointerHidden,
        PointerIconChanged,
        PointerMoved,
        Clipboard,
        Callback,
        Custom,
        FileTransfer,
        NewDisplaysAvailable,
        Chat,
        Terminate,
    }

    impl SessionEvent {
        #[diplomat::attr(auto, getter = "enum_type")]
        pub fn get_enum_type(&self) -> Result<SessionEventEnum, Box<IronVncError>> {
            let event = borrow!(self);

            let res = match event {
                ironvnc::session::SessionEvent::FramebufferSetResizing { .. } => {
                    SessionEventEnum::FramebufferSetResizing
                }
                ironvnc::session::SessionEvent::FramebufferResized { .. } => SessionEventEnum::FramebufferResized,
                ironvnc::session::SessionEvent::FramebufferUpdated { .. } => SessionEventEnum::FramebufferUpdated,
                ironvnc::session::SessionEvent::PointerIconRestored => SessionEventEnum::PointerIconRestored,
                ironvnc::session::SessionEvent::PointerHidden => SessionEventEnum::PointerHidden,
                ironvnc::session::SessionEvent::PointerIconChanged => SessionEventEnum::PointerIconChanged,
                ironvnc::session::SessionEvent::PointerMoved { .. } => SessionEventEnum::PointerMoved,
                ironvnc::session::SessionEvent::Clipboard { .. } => SessionEventEnum::Clipboard,
                ironvnc::session::SessionEvent::Callback { .. } => SessionEventEnum::Callback,
                ironvnc::session::SessionEvent::Custom { .. } => SessionEventEnum::Custom,
                ironvnc::session::SessionEvent::FileTransfer { .. } => SessionEventEnum::FileTransfer,
                ironvnc::session::SessionEvent::NewDisplaysAvailable => SessionEventEnum::NewDisplaysAvailable,
                ironvnc::session::SessionEvent::Chat { .. } => SessionEventEnum::Chat,
                ironvnc::session::SessionEvent::Terminate => SessionEventEnum::Terminate,
            };

            Ok(res)
        }

        /// Extracts and consumes the callback event.
        /// Returns `IncorrectEnumType` if called on any other variant.
        pub fn take_callback(&mut self) -> Result<Box<Callback>, Box<IronVncError>> {
            let event = consume!(self);

            match event {
                ironvnc::session::SessionEvent::Callback(callback) => Ok(Box::new(Callback(Some(callback)))),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        #[diplomat::attr(auto, getter = "framebuffer_resized")]
        pub fn get_framebuffer_resized(&self) -> Result<Box<FramebufferResized>, Box<IronVncError>> {
            let event = borrow!(self);
            match event {
                ironvnc::session::SessionEvent::FramebufferResized { width, height } => {
                    Ok(Box::new(FramebufferResized {
                        width: *width,
                        height: *height,
                    }))
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        #[diplomat::attr(auto, getter = "pointer_moved")]
        pub fn get_pointer_moved(&self) -> Result<Box<PointerMoved>, Box<IronVncError>> {
            let event = borrow!(self);
            match event {
                ironvnc::session::SessionEvent::PointerMoved { x, y } => Ok(Box::new(PointerMoved { x: *x, y: *y })),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        #[diplomat::attr(auto, getter = "framebuffer_updated")]
        pub fn get_framebuffer_updated(&self) -> Result<Box<FramebufferUpdated>, Box<IronVncError>> {
            let event = borrow!(self);

            match event {
                ironvnc::session::SessionEvent::FramebufferUpdated {
                    top,
                    left,
                    width,
                    height,
                } => Ok(Box::new(FramebufferUpdated {
                    top: *top,
                    left: *left,
                    width: *width,
                    height: *height,
                })),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        #[diplomat::attr(auto, getter = "framebuffer_set_resizing")]
        pub fn get_framebuffer_set_resizing(&self) -> Result<bool, Box<IronVncError>> {
            let event = borrow!(self);

            match event {
                ironvnc::session::SessionEvent::FramebufferSetResizing { enabled } => Ok(enabled.to_owned()),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        /// Extract the clipboard payload from a `Clipboard` event. The event is consumed.
        /// Returns `IncorrectEnumType` if called on any other variant.
        pub fn take_clipboard(&mut self) -> Result<Box<Clipboard>, Box<IronVncError>> {
            let event = consume!(self);
            match event {
                ironvnc::session::SessionEvent::Clipboard(clipboard) => Ok(Box::new(Clipboard(clipboard))),
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        /// Check if session event is an ARD AVC event.
        pub fn is_ard_avc_event(&self) -> Result<bool, Box<IronVncError>> {
            let event = borrow!(self);
            if let ironvnc::session::SessionEvent::Custom(extension) = event {
                Ok(extension.type_id() == TypeId::of::<ironvnc::ard_avc_impl::ArdAvcEvent>())
            } else {
                Ok(false)
            }
        }

        /// Extracts an [`ArdAvcEvent`](crate::ard_avc::ffi::ArdAvcEvent) from a `Custom` event.
        /// Returns `IncorrectEnumType` if the variant is not `Custom` or if the inner
        /// extension is not an `ArdAvcEvent`.
        ///
        /// Call [`is_ard_avc_event`] first to check if an event is an ARD AVC event.
        pub fn take_ard_avc_event(&mut self) -> Result<Box<crate::ard_avc::ffi::ArdAvcEvent>, Box<IronVncError>> {
            let event = consume!(self);
            match event {
                ironvnc::session::SessionEvent::Custom(extension) => {
                    let ard_avc_event = extension
                        .downcast::<ironvnc::ard_avc_impl::ArdAvcEvent>()
                        .ok_or(IronVncErrorKind::IncorrectEnumType)?;
                    Ok(Box::new(crate::ard_avc::ffi::ArdAvcEvent(Some(ard_avc_event))))
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }
    }

    #[diplomat::opaque_mut]
    pub struct Callback(pub Option<ironvnc::session::SessionCallback>);

    impl Callback {
        pub fn call(&mut self, session: &mut Session, out_buffer: &mut WriteBuf) -> Result<(), Box<IronVncError>> {
            let callback = consume!(self);
            callback.call(&mut session.0, &mut out_buffer.0)?;
            Ok(())
        }
    }

    #[diplomat::opaque]
    pub struct FramebufferUpdated {
        top: u16,
        left: u16,
        width: u16,
        height: u16,
    }

    impl FramebufferUpdated {
        #[diplomat::attr(auto, getter = "top")]
        pub fn get_top(&self) -> u16 {
            self.top
        }

        #[diplomat::attr(auto, getter = "left")]
        pub fn get_left(&self) -> u16 {
            self.left
        }

        #[diplomat::attr(auto, getter = "width")]
        pub fn get_width(&self) -> u16 {
            self.width
        }

        #[diplomat::attr(auto, getter = "height")]
        pub fn get_height(&self) -> u16 {
            self.height
        }
    }

    #[diplomat::opaque]
    pub struct FramebufferResized {
        width: usize,
        height: usize,
    }

    impl FramebufferResized {
        #[diplomat::attr(auto, getter = "width")]
        pub fn get_width(&self) -> usize {
            self.width
        }

        #[diplomat::attr(auto, getter = "height")]
        pub fn get_height(&self) -> usize {
            self.height
        }
    }

    #[diplomat::opaque]
    pub struct PointerMoved {
        x: u16,
        y: u16,
    }

    impl PointerMoved {
        #[diplomat::attr(auto, getter = "x")]
        pub fn get_x(&self) -> u16 {
            self.x
        }

        #[diplomat::attr(auto, getter = "y")]
        pub fn get_y(&self) -> u16 {
            self.y
        }
    }

    #[diplomat::opaque]
    pub struct ChatEvent(pub ironvnc::session::ChatEvent);

    #[diplomat::opaque]
    pub struct FileTransferEvent(pub ironvnc::session::FileTransferEvent);

    #[diplomat::opaque]
    pub struct SessionCallback(pub ironvnc::session::SessionCallback);

    #[diplomat::opaque]
    pub struct Extension(pub ironvnc::session::Extension);

    #[diplomat::opaque]
    pub struct Clipboard(pub ironvnc_clipboard_types::Clipboard);

    /// Discriminator for the [`Clipboard`] payload. Only `Text` is fully unwrapped on
    /// the FFI today; `Extended` is reported for forward-compat but its inner
    /// `ExtendedClipboard` variants (Capabilities / Request / Peek / Notify / Provide)
    /// are not yet exposed across the boundary.
    pub enum ClipboardKind {
        Text,
        Extended,
    }

    impl Clipboard {
        #[diplomat::attr(auto, getter = "kind")]
        pub fn get_kind(&self) -> ClipboardKind {
            match &self.0 {
                ironvnc_clipboard_types::Clipboard::Text(_) => ClipboardKind::Text,
                ironvnc_clipboard_types::Clipboard::Extended(_) => ClipboardKind::Extended,
            }
        }

        /// Writes the UTF-8 text payload into `out`. Returns `IncorrectEnumType` when
        /// the variant is `Extended` — call [`Clipboard::get_kind`] first to avoid that.
        #[diplomat::attr(auto, getter = "text")]
        pub fn get_text(&self, out: &mut DiplomatWrite) -> Result<(), Box<IronVncError>> {
            match &self.0 {
                ironvnc_clipboard_types::Clipboard::Text(text) => {
                    let _ = write!(out, "{text}");
                    out.flush();
                    Ok(())
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }
    }
}
