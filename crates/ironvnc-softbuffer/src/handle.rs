use core::sync::atomic::AtomicBool;
use core::sync::atomic::Ordering;

use imgref::ImgVec;
use rgb::alt::ARGB8;
use smallvec::SmallVec;
use winit::event_loop::EventLoopProxy;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrontendStatus {
    Running,
    Closed,
}

impl FrontendStatus {
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn is_closed(&self) -> bool {
        matches!(self, Self::Closed)
    }
}

impl std::fmt::Display for FrontendStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Running => write!(f, "the frontend is running"),
            Self::Closed => write!(f, "the frontend event loop is closed"),
        }
    }
}

impl<T> From<winit::event_loop::EventLoopClosed<T>> for FrontendStatus {
    fn from(_: winit::event_loop::EventLoopClosed<T>) -> Self {
        Self::Closed
    }
}

// TODO: move this to ironvnc-graphics?
#[derive(Clone)]
pub struct ImageRegion {
    pub img: ImgVec<ARGB8>,
    pub top: u16,
    pub left: u16,
}

pub(crate) enum RemoteEvent {
    Connected {
        framebuffer_width: u16,
        framebuffer_height: u16,
    },
    FramebufferUpdate(SmallVec<[ImageRegion; 3]>),
    ConnectionFailure(anyhow::Error),
    PointerDefault,
    PointerHidden,
    PointerPosition {
        x: f64,
        y: f64,
    },
    ResolutionChange {
        width: u32,
        height: u32,
    },
    WindowResizable(bool),
    Terminated(anyhow::Result<()>),
}

pub struct FrontendHandle {
    proxy: EventLoopProxy<RemoteEvent>,
    // Memory ordering doesn’t matter much for this value se we’ll use `Ordering::Relaxed`.
    // Rationale is that we just want to _eventually_ know that the event loop is closed.
    is_closed: AtomicBool,
}

impl FrontendHandle {
    pub(crate) fn new(proxy: EventLoopProxy<RemoteEvent>) -> Self {
        Self {
            proxy,
            is_closed: AtomicBool::new(false),
        }
    }

    #[inline]
    pub fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::Relaxed)
    }

    pub fn emit_connected(&self, framebuffer_width: u16, framebuffer_height: u16) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::Connected {
            framebuffer_width,
            framebuffer_height,
        })
    }

    pub fn emit_single_image_region_update(&self, image_region: ImageRegion) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::FramebufferUpdate(smallvec::smallvec![image_region]))
    }

    pub fn emit_framebuffer_update(&self, image_regions: SmallVec<[ImageRegion; 3]>) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::FramebufferUpdate(image_regions))
    }

    pub fn emit_connection_failure(&self, error: anyhow::Error) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::ConnectionFailure(error))
    }

    pub fn emit_pointer_default(&self) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::PointerDefault)
    }

    pub fn emit_pointer_hidden(&self) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::PointerHidden)
    }

    pub fn emit_pointer_position(&self, x: f64, y: f64) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::PointerPosition { x, y })
    }

    pub fn emit_window_resizable(&self, resizable: bool) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::WindowResizable(resizable))
    }

    pub fn emit_resolution_change(&self, width: u32, height: u32) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::ResolutionChange { width, height })
    }

    pub fn emit_terminated(&self, result: anyhow::Result<()>) -> FrontendStatus {
        self.send_event_impl(RemoteEvent::Terminated(result))
    }

    fn send_event_impl(&self, event: RemoteEvent) -> FrontendStatus {
        match self.proxy.send_event(event) {
            Ok(()) => FrontendStatus::Running,
            Err(_) => {
                self.is_closed.store(true, Ordering::Relaxed);
                FrontendStatus::Closed
            }
        }
    }
}
