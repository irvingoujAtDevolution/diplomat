use anyhow::Context as _;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowAttributes;

#[rustfmt::skip]
pub use winit::event::WindowEvent;
pub use winit::window::{Window, WindowId};

use crate::RemoteDisplay;

pub trait ChildWindow {
    fn process_window_event(&mut self, event: WindowEvent) -> anyhow::Result<()>;
    fn poll_events(&mut self) -> anyhow::Result<()>;
    fn window_id(&self) -> WindowId;
}

pub trait Chat: ChildWindow {
    fn update(&mut self, message: String) -> anyhow::Result<()>;
}

pub trait ChatFactory {
    fn create(&self, window: Window) -> anyhow::Result<Box<dyn Chat>>;
}

pub trait SelectDisplay: ChildWindow {}

pub trait SelectDisplayFactory {
    fn create(&self, window: Window, displays: Vec<(u32, RemoteDisplay)>) -> anyhow::Result<Box<dyn SelectDisplay>>;
}

pub(crate) fn spawn_child_window(
    parent: &Window,
    width: u16,
    height: u16,
    event_loop: &ActiveEventLoop,
    title: &str,
) -> anyhow::Result<Window> {
    let window_builder = WindowAttributes::default()
        .with_title(title)
        .with_inner_size(LogicalSize::new(width, height))
        .with_visible(true);

    let attributes = with_parent_window(window_builder, parent).context("failed to build child window")?;

    event_loop
        .create_window(attributes)
        .context("failed to build child window")
}

// I wish we could just use WindowBuilder::with_parent_window, but the function on Windows spawns
// a window that only can be in area of the parent window. It's not usable in our case since we want
// the client window to be completely free. But there is WindowBuilderExtWindows::with_owner_window which is
// exactly what we want.
#[cfg(windows)]
fn with_parent_window(builder: WindowAttributes, parent: &Window) -> anyhow::Result<WindowAttributes> {
    use winit::platform::windows::WindowAttributesExtWindows as _;
    use winit::raw_window_handle::{HasWindowHandle as _, RawWindowHandle};

    let RawWindowHandle::Win32(handle) = parent.window_handle()?.as_raw() else {
        unreachable!()
    };

    Ok(builder.with_owner_window(handle.hwnd.get()))
}

#[cfg(not(windows))]
fn with_parent_window(builder: WindowAttributes, parent: &Window) -> anyhow::Result<WindowAttributes> {
    use winit::raw_window_handle::HasWindowHandle as _;
    let handle = parent.window_handle()?.as_raw();
    // Safety: `parent` has a valid window handle
    Ok(unsafe { builder.with_parent_window(Some(handle)) })
}
