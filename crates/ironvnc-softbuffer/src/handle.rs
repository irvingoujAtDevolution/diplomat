use imgref::ImgVec;
use rgb::alt::ARGB8;
use smallvec::SmallVec;
use winit::event_loop::EventLoopProxy;

pub type FrontendHandleResult = Result<(), FrontendClosedError>;

#[derive(Debug, Clone, Copy)]
pub struct FrontendClosedError;

impl std::fmt::Display for FrontendClosedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the frontend is closed")
    }
}

impl std::error::Error for FrontendClosedError {}

impl<T> From<winit::event_loop::EventLoopClosed<T>> for FrontendClosedError {
    fn from(_: winit::event_loop::EventLoopClosed<T>) -> Self {
        Self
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
    pub(crate) proxy: EventLoopProxy<RemoteEvent>,
}

impl FrontendHandle {
    pub fn emit_connected(&self, framebuffer_width: u16, framebuffer_height: u16) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::Connected {
            framebuffer_width,
            framebuffer_height,
        })?;

        Ok(())
    }

    pub fn emit_single_image_region_update(&self, image_region: ImageRegion) -> FrontendHandleResult {
        self.proxy
            .send_event(RemoteEvent::FramebufferUpdate(smallvec::smallvec![image_region]))?;
        Ok(())
    }

    pub fn emit_framebuffer_update(&self, image_regions: SmallVec<[ImageRegion; 3]>) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::FramebufferUpdate(image_regions))?;
        Ok(())
    }

    pub fn emit_connection_failure(&self, error: anyhow::Error) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::ConnectionFailure(error))?;
        Ok(())
    }

    pub fn emit_pointer_default(&self) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::PointerDefault)?;
        Ok(())
    }

    pub fn emit_pointer_hidden(&self) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::PointerHidden)?;
        Ok(())
    }

    pub fn emit_pointer_position(&self, x: f64, y: f64) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::PointerPosition { x, y })?;
        Ok(())
    }

    pub fn emit_window_resizable(&self, resizable: bool) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::WindowResizable(resizable))?;
        Ok(())
    }

    pub fn emit_resolution_change(&self, width: u32, height: u32) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::ResolutionChange { width, height })?;
        Ok(())
    }

    pub fn emit_terminated(&self, result: anyhow::Result<()>) -> FrontendHandleResult {
        self.proxy.send_event(RemoteEvent::Terminated(result))?;
        Ok(())
    }
}
