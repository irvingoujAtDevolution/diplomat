use core::num::NonZeroU32;
use std::rc::Rc;

use anyhow::Context as _;
use ironvnc_clipboard::CliprdrProxyTx;
use ironvnc_graphics::ImgRegion;
use ironvnc_input::{Keysym, NO_SYMBOL};
use softbuffer::Surface;
use tracing::{debug, error, info, trace, warn};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalSize};
use winit::event::{self, KeyEvent, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NativeKey};
pub use winit::raw_window_handle::RawWindowHandle;
use winit::window::{Window, WindowId};

use crate::file_transfer_ui::FileTransferUiFactory;
use crate::handle::{FrontendHandle, RemoteEvent};
use crate::input_event::{UiEvent, UiEventCallback};
use crate::window::{ChatFactory, SelectDisplayFactory, spawn_child_window};
use crate::{
    Chat, ChatRemoteEvent, ChatUiEvent, FileTransferUi, FileTransferUiEvent, InputEvent, RemoteDisplay, SelectDisplay,
    SelectRemoteDisplayEvent, UpdateSettingsEvent,
};

const MIN_PHYSICAL_WIDTH: u32 = 128;
const MIN_PHYSICAL_HEIGHT: u32 = 128;

const CHAT_WINDOW_WIDTH: u16 = 800;
const CHAT_WINDOW_HEIGHT: u16 = 600;
const SELECT_DISPLAY_WINDOW_WIDTH: u16 = 350;
const SELECT_DISPLAY_WINDOW_HEIGHT: u16 = 300;

type WindowSurface = (Rc<Window>, Surface<Rc<Window>, Rc<Window>>);

struct FrontendState {
    window: Option<WindowSurface>,
    cliprdr_proxy_tx: Option<CliprdrProxyTx>,
    input_callback: Option<UiEventCallback>,
    chat: Option<Box<dyn Chat>>,
    select_display: Option<Box<dyn SelectDisplay>>,
    file_transfer_ui: FileTransferUi,
    cursor_visible: bool,
    chat_factory: Option<Box<dyn ChatFactory>>,
    select_display_factory: Option<Box<dyn SelectDisplayFactory>>,
    file_transfer_ui_factory: Option<Box<dyn FileTransferUiFactory>>,
    // On macOS, `softbuffer::Buffer::present_with_damage` does not preserve the undamaged content.
    // Keep a full-frame backup so we can update only the changed regions while still
    // presenting a complete image.
    #[cfg(target_os = "macos")]
    backup_buffer: Vec<u32>,
}

pub struct Frontend {
    event_loop: EventLoop<RemoteEvent>,
    state: FrontendState,
}

impl Frontend {
    pub fn init() -> anyhow::Result<Self> {
        let event_loop = EventLoop::<RemoteEvent>::with_user_event()
            .build()
            .context("failed to build winit EventLoop")?;

        Ok(Self {
            event_loop,
            state: FrontendState {
                window: None,
                cliprdr_proxy_tx: None,
                input_callback: None,
                chat: None,
                select_display: None,
                file_transfer_ui: FileTransferUi::default(),
                cursor_visible: false,
                chat_factory: None,
                select_display_factory: None,
                file_transfer_ui_factory: None,
                #[cfg(target_os = "macos")]
                backup_buffer: Vec::new(),
            },
        })
    }

    pub fn handle(&self) -> FrontendHandle {
        FrontendHandle::new(self.event_loop.create_proxy(), self.state.cliprdr_proxy_tx.clone())
    }

    pub fn set_cliprdr_proxy_tx(&mut self, proxy: CliprdrProxyTx) {
        self.state.cliprdr_proxy_tx = Some(proxy);
    }

    pub fn set_chat_factory(&mut self, chat_factory: Box<dyn ChatFactory>) {
        self.state.chat_factory = Some(chat_factory);
    }

    pub fn set_select_display_factory(&mut self, select_display_factory: Box<dyn SelectDisplayFactory>) {
        self.state.select_display_factory = Some(select_display_factory);
    }

    pub fn set_file_transfer_ui_factory(&mut self, file_transfer_ui_factory: Box<dyn FileTransferUiFactory>) {
        self.state.file_transfer_ui_factory = Some(file_transfer_ui_factory);
    }

    pub fn run(self, input_callback: impl Into<UiEventCallback>, cursor_visible: bool) -> anyhow::Result<()> {
        let Frontend { event_loop, mut state } = self;

        state.input_callback = Some(input_callback.into());
        state.cursor_visible = cursor_visible;

        event_loop.run_app(&mut state).map_err(|err| err.into())
    }
}

impl ApplicationHandler<RemoteEvent> for FrontendState {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let window_attributes = Window::default_attributes().with_title("IronVNC");
        let window = match event_loop.create_window(window_attributes) {
            Ok(window) => window,
            Err(error) => {
                error!(%error, "Failed to create window");
                event_loop.exit();
                return;
            }
        };

        let window = Rc::new(window);

        let context = match softbuffer::Context::new(Rc::clone(&window)) {
            Ok(context) => context,
            Err(error) => {
                error!(%error, "Failed to initialize softbuffer context");
                event_loop.exit();
                return;
            }
        };

        let surface = match Surface::new(&context, Rc::clone(&window)) {
            Ok(surface) => surface,
            Err(error) => {
                error!(%error, "Failed to create surface");
                event_loop.exit();
                return;
            }
        };

        window.set_resizable(false);
        window.set_cursor_visible(self.cursor_visible);

        self.window = Some((window, surface));
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: RemoteEvent) {
        let Some((window, surface)) = self.window.as_mut() else {
            return;
        };

        let input_callback = self.input_callback.as_mut().expect("input_callback must be present");

        event_loop.set_control_flow(ControlFlow::Wait);

        let mut exit_result = Ok(());
        let exit_result_ref = &mut exit_result;

        match event {
            RemoteEvent::FramebufferUpdate(regions) => {
                let physical_size = window.inner_size();

                // We can have width and height equal 0 if window is minimized.
                if physical_size.width == 0 || physical_size.height == 0 {
                    return;
                }

                if let Err(error) = surface.resize(
                    NonZeroU32::new(physical_size.width).expect("`physical_size.width` is checked to not be 0"),
                    NonZeroU32::new(physical_size.height).expect("`physical_size.height` is checked to not be 0"),
                ) {
                    error!(%error, "Failed to resize surface");
                    return;
                }

                let mut dst = surface.buffer_mut().expect("surface buffer");

                // NOTE: Since softbuffer is using u32, we really mean the width, not the stride
                let surface_width = usize::try_from(physical_size.width)
                    .expect("we don't handle `physical_size.width` more than usize::MAX");

                cfg_select! {
                    target_os = "macos" => {
                         let surface_height = physical_size
                            .height
                            .try_into()
                            .expect("we don't handle `physical_size.height` more than usize::MAX");

                        present_with_damaged_macos(
                            &mut dst,
                            PhysicalSize::new(surface_width, surface_height),
                            &regions,
                            &mut self.backup_buffer,
                        );

                        // Notify winit that we’re about to submit buffer to the windowing system
                        window.pre_present_notify();
                        // Present the buffer, actually drawing into the window
                        dst.present().expect("buffer present")
                    }
                    _ => {
                         // TODO(@CBenoit): if softbuffer allows us to work with &[u8] instead,
                        //     we can use `rgb::AsPixels` trait to get a nice performance boost
                        //     https://docs.rs/rgb/latest/rgb/trait.AsPixels.html
                        //     We need to stay tuned for softbuffer API updates.
                        //     Relevant issue: https://github.com/rust-windowing/softbuffer/issues/98
                        // See also: https://github.com/Devolutions/IronVNC/pull/212#discussion_r1418026517
                        fill_region(&regions, dst.as_mut(), surface_width);

                        let damage_regions: Vec<_> = regions
                            .iter()
                            .map(|region| {
                                let width = NonZeroU32::try_from(region.width())
                                    .expect("we don't handle `region.width` more than u32::MAX");
                                let height = NonZeroU32::try_from(region.height())
                                    .expect("we don't handle `region.height` more than u32::MAX");

                                softbuffer::Rect {
                                    x: u32::try_from(region.left()).expect("we don't handle `left` more than u32::MAX"),
                                    y: u32::try_from(region.top()).expect("we don't handle `top` more than u32::MAX"),
                                    width,
                                    height,
                                }
                            })
                            .collect();

                        // Notify winit that we’re about to submit buffer to the windowing system
                        window.pre_present_notify();
                        // Present the buffer, actually drawing into the window
                        dst.present_with_damage(damage_regions.as_slice())
                            .expect("buffer present");
                    }
                }
            }
            RemoteEvent::ConnectionFailure(error) => {
                *exit_result_ref = Err(error);
            }
            RemoteEvent::Terminated(result) => {
                *exit_result_ref = result;
                event_loop.exit();
            }
            RemoteEvent::PointerHidden => {
                window.set_cursor_visible(false);
            }
            RemoteEvent::PointerDefault => {
                window.set_cursor_visible(true);
            }
            RemoteEvent::PointerPosition { x, y } => {
                if let Err(error) = window.set_cursor_position(LogicalPosition::new(x, y)) {
                    warn!(%error, "Failed to set cursor position");
                }
            }
            RemoteEvent::WindowResizable(resizable) => {
                window.set_resizable(resizable);
            }
            RemoteEvent::ResolutionChange { width, height } => {
                let current_size = window.inner_size();

                let width = width.try_into().expect("width won't exceed u32::MAX (4294967295)");
                let height = height.try_into().expect("height won't exceed u32::MAX (4294967295)");
                let new_size = PhysicalSize::new(width, height);

                // Do nothing if the current size is identical.
                if new_size != current_size {
                    let _ = window.request_inner_size(new_size);

                    reconfigure_window_min_max(window);
                }
            }
            RemoteEvent::Connected {
                framebuffer_width,
                framebuffer_height,
            } => {
                let _ = window.request_inner_size(PhysicalSize::new(framebuffer_width, framebuffer_height));
            }
            RemoteEvent::Chat(event) => {
                if let Err(err) = handle_chat_event(
                    &mut self.chat,
                    event,
                    self.chat_factory.as_deref(),
                    input_callback,
                    window,
                    event_loop,
                ) {
                    *exit_result_ref = Err(err);
                }
            }
            RemoteEvent::SelectDisplay(event) => {
                if let Err(err) = handle_select_display_event(
                    &mut self.select_display,
                    self.select_display_factory.as_deref(),
                    window,
                    event,
                    event_loop,
                ) {
                    *exit_result_ref = Err(err);
                }
            }
            RemoteEvent::FileTransfer(event) => {
                if let Err(err) = self.file_transfer_ui.handle_file_transfer_ui_event(event) {
                    *exit_result_ref = Err(err);
                }
            }
            RemoteEvent::UpdateSettings(event) => match event {
                UpdateSettingsEvent::FileTransferUi(settings) => {
                    self.file_transfer_ui.settings = settings;
                }
            },
        }

        if input_callback.is_closed() {
            event_loop.exit()
        }

        if let Err(error) = exit_result {
            error!(error = format!("{error:#}"));
            event_loop.exit();
        };
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
        let Some((window, _)) = self.window.as_mut() else {
            return;
        };

        event_loop.set_control_flow(ControlFlow::Wait);

        let mut exit_result = Ok(());
        let exit_result_ref = &mut exit_result;

        let input_callback = self.input_callback.as_mut().expect("input_callback must be present");
        if window_id == window.id() {
            match event {
                WindowEvent::Resized(physical_size) => {
                    // NOTE: UI may send spurious WindowResize events after `window.request_inner_size()`.

                    let logical_size = LogicalSize::<u32>::from_physical(physical_size, window.scale_factor());
                    debug!(?physical_size, ?logical_size, "Resized");

                    let width: u16 = physical_size
                        .width
                        .try_into()
                        .expect("we don't handle `width` more than 16::MAX");
                    let height: u16 = physical_size
                        .height
                        .try_into()
                        .expect("we don't handle `height` more than 16::MAX");

                    reconfigure_window_min_max(window);

                    input_callback.on_event(UiEvent::WindowResize { width, height });
                }
                WindowEvent::ScaleFactorChanged {
                    mut inner_size_writer, ..
                } => {
                    cfg_select! {
                        target_os = "macos" => {
                            let _ = inner_size_writer;
                            // On macOS, when the scale factor changes, the window size is automatically
                            // adjusted by the system to keep the same physical size. So, we don't need to do anything here.
                        }
                        _ => {
                            let current_size = window.inner_size();

                            // Keep physical window dimensions constant since the Surface buffer is written in the physical pixels, not logical.
                            match inner_size_writer
                                .request_inner_size(PhysicalSize::new(current_size.width, current_size.height))
                            {
                                Ok(_) => (),
                                Err(err) => *exit_result_ref = Err(anyhow::Error::new(err)),
                            }
                        }
                    }
                }
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::DroppedFile(path) => {
                    input_callback.on_event(UiEvent::FileDropped(path));
                }
                WindowEvent::KeyboardInput { event, .. } => {
                    let KeyEvent {
                        logical_key,
                        state,
                        location,
                        ..
                    } = event;

                    let is_down = state.is_pressed();
                    match logical_key {
                        Key::Named(named) => {
                            if let Some(key) = winit_named_key_to_x11_keysym_special_keys(named, location) {
                                debug!(is_down, ?named, ?key, "Received a special key event");
                                // Open chat hotkey
                                if key == Keysym::F1 && self.chat.is_none() {
                                    if let Some(chat_factory) = self.chat_factory.as_ref() {
                                        match spawn_chat_window(window, event_loop, chat_factory.as_ref()) {
                                            Ok(chat) => {
                                                self.chat = Some(chat);
                                                input_callback.on_event(ChatUiEvent::Open);
                                            }
                                            Err(err) => {
                                                *exit_result_ref = Err(err);
                                            }
                                        }
                                    }
                                } else if key == Keysym::F2 && self.select_display.is_none() {
                                    input_callback.on_event(UiEvent::SelectDisplaysRequested);
                                } else if key == Keysym::F3 && self.file_transfer_ui.window.is_none() {
                                    if let Some(file_transfer_ui_factory) = self.file_transfer_ui_factory.as_ref() {
                                        match self.file_transfer_ui.spawn_file_transfer_ui_window(
                                            window,
                                            event_loop,
                                            file_transfer_ui_factory.as_ref(),
                                        ) {
                                            Ok(()) => {
                                                input_callback
                                                    .on_event(UiEvent::FileTransferUi(FileTransferUiEvent::Open));
                                                input_callback
                                                    .on_event(UiEvent::FileTransferUi(FileTransferUiEvent::ListDrives))
                                            }
                                            Err(err) => {
                                                *exit_result_ref = Err(err);
                                            }
                                        }
                                    }
                                } else {
                                    input_callback.on_event(InputEvent::Key { is_down, key });
                                }
                            } else {
                                debug!("Cannot map {named:?} special key to X11 one");
                            }
                        }
                        Key::Character(unicode_characters) => {
                            unicode_characters.chars().for_each(|character| {
                                let mut key = Keysym::from_char(character);
                                if key != NO_SYMBOL {
                                    if location == winit::keyboard::KeyLocation::Numpad {
                                        if let Some(keypad_key) = convert_key_to_keypad_key(key) {
                                            trace!("Re-mapped {key:?} to {keypad_key:?}");
                                            key = keypad_key;
                                        } else {
                                            debug!("Cannot map {key:?} into a keypad key");
                                        }
                                    }
                                    debug!(is_down, ?unicode_characters, ?key, "Received a unicode key event");
                                    input_callback.on_event(InputEvent::Key { is_down, key });
                                } else {
                                    warn!(?unicode_characters, "Unknown mapping for Unicode character");
                                }
                            });
                        }
                        Key::Dead(_) => {
                            // NOTE: it means that a character is in the process of being typed using several keystrokes (`^` + `e` ⇒ `ê`),
                            // but, we only have handle "fully typed" characters, converting them into a X11 `SymKey`
                        }
                        Key::Unidentified(native_key) => match native_key {
                            NativeKey::Xkb(key) => {
                                let key = Keysym::from(key);
                                debug!(is_down, ?key, "Received a native XKB event");
                                input_callback.on_event(InputEvent::Key { is_down, key });
                            }
                            _ => warn!(key = ?native_key, "Unidentified native key"),
                        },
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    #[expect(
                        clippy::as_conversions,
                        reason = "there is no other way when casting from float to an integer type"
                    )]
                    input_callback.on_event(InputEvent::PointerMoved {
                        x: position.x as u16,
                        y: position.y as u16,
                    });
                }
                WindowEvent::MouseWheel { delta, phase, .. } => {
                    trace!(?delta, ?phase, "Received mouse wheel event");

                    match delta {
                        event::MouseScrollDelta::LineDelta(delta_line_x, delta_line_y) => {
                            if delta_line_x.abs() > 0.001 || delta_line_y.abs() > 0.001 {
                                input_callback.on_event(InputEvent::MouseWheelLine {
                                    delta_line_x,
                                    delta_line_y,
                                });
                            }
                        }
                        event::MouseScrollDelta::PixelDelta(delta) => {
                            if delta.x.abs() > 0.001 || delta.y.abs() > 0.001 {
                                let wheel_state = match phase {
                                    TouchPhase::Started => ironvnc_input::TouchPhase::Started,
                                    TouchPhase::Moved => ironvnc_input::TouchPhase::Moved,
                                    TouchPhase::Ended => ironvnc_input::TouchPhase::Ended,
                                    TouchPhase::Cancelled => ironvnc_input::TouchPhase::Cancelled,
                                };

                                #[expect(
                                    clippy::as_conversions,
                                    reason = "there is no other way to cast from f64 to f32"
                                )]
                                let (delta_pixel_x, delta_pixel_y) = { (delta.x as f32, delta.y as f32) };

                                input_callback.on_event(InputEvent::MouseWheelPixel {
                                    delta_pixel_x,
                                    delta_pixel_y,
                                    state: wheel_state,
                                });
                            }
                        }
                    };
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    trace!(?button, ?state, "Received mouse input event");

                    let button = match button {
                        event::MouseButton::Left => ironvnc_input::MouseButton::Left,
                        event::MouseButton::Right => ironvnc_input::MouseButton::Right,
                        event::MouseButton::Middle => ironvnc_input::MouseButton::Middle,
                        event::MouseButton::Back => ironvnc_input::MouseButton::X1,
                        event::MouseButton::Forward => ironvnc_input::MouseButton::X2,
                        event::MouseButton::Other(native_button) => {
                            if let Some(button) = ironvnc_input::MouseButton::from_native_button(native_button) {
                                button
                            } else {
                                return;
                            }
                        }
                    };

                    input_callback.on_event(InputEvent::MouseButton {
                        is_down: state.is_pressed(),
                        button,
                    });
                }
                WindowEvent::RedrawRequested => {
                    // https://docs.rs/winit/0.29.3/winit/window/struct.Window.html#method.request_redraw
                    // As per winit documentation:
                    // > Applications should always aim to redraw whenever they receive a RedrawRequested event.
                    // However, as of today, the framebuffer is held by the "backend" (session runner) and we can’t
                    // redraw immediately. Instead, we forward the redraw request and wait for a FramebufferUpdate
                    // event.
                    trace!("RedrawRequested");
                    input_callback.on_event(UiEvent::RedrawRequested);
                }
                _ => {}
            }
        } else if self.chat.as_ref().is_some_and(|chat| window_id == chat.window_id()) {
            let chat = self
                .chat
                .as_mut()
                .expect("should be safe to unwrap() since we checked that chat isn't None above ");

            let resl = if event == WindowEvent::CloseRequested {
                let resl = chat.process_window_event(event);
                input_callback.on_event(ChatUiEvent::Close);
                self.chat = None;
                resl
            } else {
                chat.process_window_event(event)
            };

            if let Err(err) = resl {
                *exit_result_ref = Err(err);
            }
        } else if self
            .select_display
            .as_ref()
            .is_some_and(|select_display| window_id == select_display.window_id())
        {
            let select_display_app = self
                .select_display
                .as_mut()
                .expect("should be safe to unwrap() since we checked that chat isn't None above");

            let resl = if event == WindowEvent::CloseRequested {
                let resl = select_display_app.process_window_event(event);
                self.select_display = None;
                resl
            } else {
                select_display_app.process_window_event(event)
            };

            if let Err(err) = resl {
                *exit_result_ref = Err(err);
            }
        } else if self
            .file_transfer_ui
            .window
            .as_ref()
            .is_some_and(|file_transfer_ui| window_id == file_transfer_ui.window_id())
        {
            let file_transfer_ui_app = self
                .file_transfer_ui
                .window
                .as_mut()
                .expect("should be safe to unwrap() since we checked that chat isn't None above");

            let resl = if event == WindowEvent::CloseRequested {
                if file_transfer_ui_app.is_file_transfer_ongoing() && !self.file_transfer_ui.settings.cancel_transfer {
                    Ok(())
                } else {
                    let resl = file_transfer_ui_app.process_window_event(event);
                    input_callback.on_event(UiEvent::FileTransferUi(FileTransferUiEvent::Close));
                    self.file_transfer_ui.window = None;
                    resl
                }
            } else {
                file_transfer_ui_app.process_window_event(event)
            };

            if let Err(err) = resl {
                *exit_result_ref = Err(err);
            }
        }

        if let Some(chat) = self.chat.as_mut()
            && let Err(err) = chat.poll_events()
        {
            *exit_result_ref = Err(err);
        }

        if let Some(select_display) = self.select_display.as_mut()
            && let Err(err) = select_display.poll_events()
        {
            *exit_result_ref = Err(err);
        }

        if let Some(file_transfer_ui) = self.file_transfer_ui.window.as_mut()
            && let Err(err) = file_transfer_ui.poll_events()
        {
            *exit_result_ref = Err(err);
        }

        if let Err(error) = exit_result {
            error!(error = format!("{error:#}"));
            event_loop.exit();
        };
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(cliprdr_proxy) = &self.cliprdr_proxy_tx {
            cliprdr_proxy.send_terminate();
        }

        let input_callback = self.input_callback.as_mut().expect("input_callback must be present");
        input_callback.on_event(UiEvent::WindowClosed);
    }
}

/// Converts keysyms to their keypad analogues, if any.
fn convert_key_to_keypad_key(key: Keysym) -> Option<Keysym> {
    match key {
        Keysym::_0 => Some(Keysym::KP_0),
        Keysym::_1 => Some(Keysym::KP_1),
        Keysym::_2 => Some(Keysym::KP_2),
        Keysym::_3 => Some(Keysym::KP_3),
        Keysym::_4 => Some(Keysym::KP_4),
        Keysym::_5 => Some(Keysym::KP_5),
        Keysym::_6 => Some(Keysym::KP_6),
        Keysym::_7 => Some(Keysym::KP_7),
        Keysym::_8 => Some(Keysym::KP_8),
        Keysym::_9 => Some(Keysym::KP_9),
        Keysym::F1 => Some(Keysym::KP_F1),
        Keysym::F2 => Some(Keysym::KP_F2),
        Keysym::F3 => Some(Keysym::KP_F3),
        Keysym::F4 => Some(Keysym::KP_F4),
        Keysym::plus => Some(Keysym::KP_Add),
        Keysym::minus => Some(Keysym::KP_Subtract),
        Keysym::slash => Some(Keysym::KP_Divide),
        Keysym::period => Some(Keysym::KP_Decimal),
        Keysym::comma => Some(Keysym::KP_Separator),
        Keysym::asterisk => Some(Keysym::KP_Multiply),
        Keysym::equal => Some(Keysym::KP_Equal),
        Keysym::Delete => Some(Keysym::KP_Delete),
        Keysym::Insert => Some(Keysym::KP_Insert),
        Keysym::Begin => Some(Keysym::KP_Begin),
        Keysym::End => Some(Keysym::KP_End),
        Keysym::Page_Up => Some(Keysym::KP_Page_Up),
        Keysym::Page_Down => Some(Keysym::KP_Page_Down),
        // Keysym::Page_Up has the same value, so it won't ever reach this.
        // Keysym::Next => Some(Keysym::KP_Next),
        // Keysym::Page_Down has the same value, so it won't ever match this.
        // Keysym::Prior => Some(Keysym::KP_Prior),
        Keysym::Up => Some(Keysym::KP_Up),
        Keysym::Down => Some(Keysym::KP_Down),
        Keysym::Right => Some(Keysym::KP_Right),
        Keysym::Left => Some(Keysym::KP_Left),
        Keysym::Home => Some(Keysym::KP_Home),
        Keysym::Return => Some(Keysym::KP_Enter),
        Keysym::Tab => Some(Keysym::KP_Tab),
        Keysym::space => Some(Keysym::KP_Space),
        _ => None,
    }
}

/// Converts named keys to X11 keysym.
///
/// Note that this function only converts special keys. Use Unicode characters for the remaining.
fn winit_named_key_to_x11_keysym_special_keys(
    named_key: winit::keyboard::NamedKey,
    location: winit::keyboard::KeyLocation,
) -> Option<Keysym> {
    use winit::keyboard::{KeyLocation, NamedKey};

    let keysym = match named_key {
        NamedKey::Backspace => Keysym::BackSpace,
        NamedKey::Tab if location == KeyLocation::Numpad => Keysym::KP_Tab,
        NamedKey::Tab => Keysym::Tab,
        NamedKey::Clear => Keysym::Clear,
        NamedKey::Enter if location == KeyLocation::Numpad => Keysym::KP_Enter,
        NamedKey::Enter => Keysym::Return,
        NamedKey::Pause => Keysym::Pause,
        NamedKey::ScrollLock => Keysym::Scroll_Lock,
        NamedKey::PrintScreen => Keysym::Sys_Req,
        NamedKey::Escape => Keysym::Escape,
        NamedKey::Delete if location == KeyLocation::Numpad => Keysym::KP_Delete,
        NamedKey::Delete => Keysym::Delete,
        NamedKey::Compose => Keysym::Multi_key,
        NamedKey::CodeInput => Keysym::Codeinput,
        NamedKey::SingleCandidate => Keysym::SingleCandidate,
        NamedKey::AllCandidates => Keysym::MultipleCandidate,
        NamedKey::PreviousCandidate => Keysym::PreviousCandidate,
        NamedKey::KanjiMode => Keysym::Kanji,
        NamedKey::NonConvert => Keysym::Muhenkan,
        NamedKey::Convert => Keysym::Henkan_Mode,
        NamedKey::Romaji => Keysym::Romaji,
        NamedKey::Hiragana => Keysym::Hiragana,
        NamedKey::HiraganaKatakana => Keysym::Hiragana_Katakana,
        NamedKey::Zenkaku => Keysym::Zenkaku,
        NamedKey::Hankaku => Keysym::Hankaku,
        NamedKey::ZenkakuHankaku => Keysym::Zenkaku_Hankaku,
        NamedKey::KanaMode => Keysym::Kana_Lock,
        NamedKey::Alphanumeric => Keysym::Eisu_Shift,
        NamedKey::Home if location == KeyLocation::Numpad => Keysym::KP_Home,
        NamedKey::Home => Keysym::Home,
        NamedKey::ArrowLeft if location == KeyLocation::Numpad => Keysym::KP_Left,
        NamedKey::ArrowLeft => Keysym::Left,
        NamedKey::ArrowUp if location == KeyLocation::Numpad => Keysym::KP_Up,
        NamedKey::ArrowUp => Keysym::Up,
        NamedKey::ArrowRight if location == KeyLocation::Numpad => Keysym::KP_Right,
        NamedKey::ArrowRight => Keysym::Right,
        NamedKey::ArrowDown if location == KeyLocation::Numpad => Keysym::KP_Down,
        NamedKey::ArrowDown => Keysym::Down,
        NamedKey::PageUp if location == KeyLocation::Numpad => Keysym::KP_Page_Up,
        NamedKey::PageUp => Keysym::Page_Up,
        NamedKey::PageDown if location == KeyLocation::Numpad => Keysym::KP_Page_Down,
        NamedKey::PageDown => Keysym::Page_Down,
        NamedKey::End if location == KeyLocation::Numpad => Keysym::KP_End,
        NamedKey::End => Keysym::End,
        NamedKey::Select => Keysym::Select,
        NamedKey::Execute => Keysym::Execute,
        NamedKey::Insert if location == KeyLocation::Numpad => Keysym::KP_Insert,
        NamedKey::Insert => Keysym::Insert,
        NamedKey::Undo => Keysym::Undo,
        NamedKey::Redo => Keysym::Redo,
        NamedKey::ContextMenu => Keysym::Menu,
        NamedKey::Find => Keysym::Find,
        NamedKey::Cancel => Keysym::Cancel,
        NamedKey::Help => Keysym::Help,
        NamedKey::ModeChange => Keysym::Mode_switch,
        NamedKey::NumLock => Keysym::Num_Lock,
        NamedKey::F1 if location == KeyLocation::Numpad => Keysym::KP_F1,
        NamedKey::F1 => Keysym::F1,
        NamedKey::F2 if location == KeyLocation::Numpad => Keysym::KP_F2,
        NamedKey::F2 => Keysym::F2,
        NamedKey::F3 if location == KeyLocation::Numpad => Keysym::KP_F3,
        NamedKey::F3 => Keysym::F3,
        NamedKey::F4 if location == KeyLocation::Numpad => Keysym::KP_F4,
        NamedKey::F4 => Keysym::F4,
        NamedKey::F5 => Keysym::F5,
        NamedKey::F6 => Keysym::F6,
        NamedKey::F7 => Keysym::F7,
        NamedKey::F8 => Keysym::F8,
        NamedKey::F9 => Keysym::F9,
        NamedKey::F10 => Keysym::F10,
        NamedKey::F11 => Keysym::F11,
        NamedKey::F12 => Keysym::F12,
        NamedKey::F13 => Keysym::F13,
        NamedKey::F14 => Keysym::F14,
        NamedKey::F15 => Keysym::F15,
        NamedKey::F16 => Keysym::F16,
        NamedKey::F17 => Keysym::F17,
        NamedKey::F18 => Keysym::F18,
        NamedKey::F19 => Keysym::F19,
        NamedKey::F20 => Keysym::F20,
        NamedKey::F21 => Keysym::F21,
        NamedKey::F22 => Keysym::F22,
        NamedKey::F23 => Keysym::F23,
        NamedKey::F24 => Keysym::F24,
        NamedKey::F25 => Keysym::F25,
        NamedKey::F26 => Keysym::F26,
        NamedKey::F27 => Keysym::F27,
        NamedKey::F28 => Keysym::F28,
        NamedKey::F29 => Keysym::F29,
        NamedKey::F30 => Keysym::F30,
        NamedKey::F31 => Keysym::F31,
        NamedKey::F32 => Keysym::F32,
        NamedKey::F33 => Keysym::F33,
        NamedKey::F34 => Keysym::F34,
        NamedKey::F35 => Keysym::F35,
        NamedKey::Shift if location == KeyLocation::Left => Keysym::Shift_L,
        NamedKey::Shift if location == KeyLocation::Right => Keysym::Shift_R,
        NamedKey::Control if location == KeyLocation::Left => Keysym::Control_L,
        NamedKey::Control if location == KeyLocation::Right => Keysym::Control_R,
        NamedKey::CapsLock => Keysym::Caps_Lock,
        NamedKey::Alt if location == KeyLocation::Left => Keysym::Alt_L,
        NamedKey::Alt if location == KeyLocation::Right => Keysym::Alt_R,
        NamedKey::Super if location == KeyLocation::Left => Keysym::Super_L,
        NamedKey::Super if location == KeyLocation::Right => Keysym::Super_R,
        NamedKey::Hyper if location == KeyLocation::Left => Keysym::Hyper_L,
        NamedKey::Hyper if location == KeyLocation::Right => Keysym::Hyper_R,
        NamedKey::AltGraph => Keysym::ISO_Level3_Shift,
        NamedKey::GroupNext => Keysym::ISO_Next_Group,
        NamedKey::GroupPrevious => Keysym::ISO_Prev_Group,
        NamedKey::GroupFirst => Keysym::ISO_First_Group,
        NamedKey::GroupLast => Keysym::ISO_Last_Group,
        NamedKey::EraseEof => Keysym::_3270_EraseEOF,
        NamedKey::Attn => Keysym::_3270_Attn,
        NamedKey::Play => Keysym::_3270_Play,
        NamedKey::ExSel => Keysym::_3270_ExSelect,
        NamedKey::CrSel => Keysym::_3270_CursorSelect,
        NamedKey::Space if location == KeyLocation::Numpad => Keysym::KP_Space,
        NamedKey::Space => Keysym::space,
        NamedKey::BrightnessUp => Keysym::XF86_MonBrightnessUp,
        NamedKey::BrightnessDown => Keysym::XF86_MonBrightnessDown,
        NamedKey::Standby => Keysym::XF86_Standby,
        NamedKey::AudioVolumeDown => Keysym::XF86_AudioLowerVolume,
        NamedKey::AudioVolumeUp => Keysym::XF86_AudioRaiseVolume,
        NamedKey::MediaPlay => Keysym::XF86_AudioPlay,
        NamedKey::MediaStop => Keysym::XF86_AudioStop,
        NamedKey::MediaTrackPrevious => Keysym::XF86_AudioPrev,
        NamedKey::MediaTrackNext => Keysym::XF86_AudioNext,
        NamedKey::BrowserHome => Keysym::XF86_HomePage,
        NamedKey::LaunchMail => Keysym::XF86_Mail,
        NamedKey::BrowserSearch => Keysym::XF86_Search,
        NamedKey::MediaRecord => Keysym::XF86_AudioRecord,
        NamedKey::LaunchApplication2 => Keysym::XF86_Calculator,
        NamedKey::LaunchCalendar => Keysym::XF86_Calendar,
        NamedKey::Power => Keysym::XF86_PowerDown,
        NamedKey::BrowserBack => Keysym::XF86_Back,
        NamedKey::BrowserForward => Keysym::XF86_Forward,
        NamedKey::BrowserRefresh => Keysym::XF86_Refresh,
        NamedKey::WakeUp => Keysym::XF86_WakeUp,
        NamedKey::Eject => Keysym::XF86_Eject,
        NamedKey::LaunchScreenSaver => Keysym::XF86_ScreenSaver,
        NamedKey::LaunchWebBrowser => Keysym::XF86_WWW,
        NamedKey::BrowserFavorites => Keysym::XF86_Favorites,
        NamedKey::MediaPause => Keysym::XF86_AudioPause,
        NamedKey::LaunchApplication1 => Keysym::XF86_MyComputer,
        NamedKey::MediaRewind => Keysym::XF86_AudioRewind,
        NamedKey::Close => Keysym::XF86_Close,
        NamedKey::Copy => Keysym::XF86_Copy,
        NamedKey::Cut => Keysym::XF86_Cut,
        NamedKey::LaunchSpreadsheet => Keysym::XF86_Excel,
        NamedKey::LogOff => Keysym::XF86_LogOff,
        NamedKey::New => Keysym::XF86_New,
        NamedKey::Open => Keysym::XF86_Open,
        NamedKey::Paste => Keysym::XF86_Paste,
        NamedKey::LaunchPhone => Keysym::XF86_Phone,
        NamedKey::MailReply => Keysym::XF86_Reply,
        NamedKey::Save => Keysym::XF86_Save,
        NamedKey::MailSend => Keysym::XF86_Send,
        NamedKey::SpellCheck => Keysym::XF86_Spell,
        NamedKey::SplitScreenToggle => Keysym::XF86_SplitScreen,
        NamedKey::LaunchMediaPlayer => Keysym::XF86_Video,
        NamedKey::LaunchWordProcessor => Keysym::XF86_Word,
        NamedKey::ZoomIn => Keysym::XF86_ZoomIn,
        NamedKey::ZoomOut => Keysym::XF86_ZoomOut,
        NamedKey::LaunchWebCam => Keysym::XF86_WebCam,
        NamedKey::MailForward => Keysym::XF86_MailForward,
        NamedKey::LaunchMusicPlayer => Keysym::XF86_Music,
        NamedKey::MediaFastForward => Keysym::XF86_AudioForward,
        NamedKey::RandomToggle => Keysym::XF86_AudioRandomPlay,
        NamedKey::Subtitle => Keysym::XF86_Subtitle,
        NamedKey::MediaAudioTrack => Keysym::XF86_AudioCycleTrack,
        NamedKey::Hibernate => Keysym::XF86_Hibernate,
        NamedKey::AudioVolumeMute => Keysym::XF86_AudioMute,
        NamedKey::VideoModeNext => Keysym::XF86_Next_VMode,
        _ => return None,
    };

    Some(keysym)
}

fn reconfigure_window_min_max(window: &Window) {
    // Set the max and min window sizes so the user can resize within the range.
    // Otherwise even if `window.set_resizable(true)` has been called, the user wouldn't be able to resize
    // as `winit` have max_inner_size equal to min_inner_size by default (confirmed on Wayland), so the resize range is 0.
    if let Some(monitor) = window.current_monitor() {
        window.set_max_inner_size(Some(monitor.size()));
        window.set_min_inner_size(Some(PhysicalSize::new(MIN_PHYSICAL_WIDTH, MIN_PHYSICAL_HEIGHT)));
    }
}

fn spawn_chat_window(
    parent: &Window,
    event_loop: &ActiveEventLoop,
    chat_factory: &dyn ChatFactory,
) -> anyhow::Result<Box<dyn Chat>> {
    let chat_window = spawn_child_window(
        parent,
        CHAT_WINDOW_WIDTH,
        CHAT_WINDOW_HEIGHT,
        event_loop,
        "IronVNC Chat",
    )
    .context("failed to spawn a chat window")?;

    chat_factory.create(chat_window).context("failed to create a chat")
}

fn handle_chat_event(
    mut chat: &mut Option<Box<dyn Chat>>,
    event: ChatRemoteEvent,
    chat_factory: Option<&dyn ChatFactory>,
    input_callback: &mut UiEventCallback,
    window: &Window,
    event_loop: &ActiveEventLoop,
) -> anyhow::Result<()> {
    match event {
        ChatRemoteEvent::Open => {
            if let Some(chat_factory) = chat_factory {
                *chat = Some(spawn_chat_window(window, event_loop, chat_factory)?);
                input_callback.on_event(ChatUiEvent::Open);
            }
        }
        ChatRemoteEvent::Message(message) => {
            if let Some(chat) = &mut chat {
                chat.update(message)?
            }
        }
        ChatRemoteEvent::Finish => {
            if let Some(chat) = &mut chat {
                chat.process_window_event(WindowEvent::CloseRequested)?;
            };

            *chat = None;
        }
    }

    if let Some(chat) = &mut chat {
        chat.poll_events()?
    }

    Ok(())
}

fn spawn_select_display_window(
    parent: &Window,
    event_loop: &ActiveEventLoop,
    select_display_factory: &dyn SelectDisplayFactory,
    displays: Vec<(u32, RemoteDisplay)>,
) -> anyhow::Result<Box<dyn SelectDisplay>> {
    let display_select_window = spawn_child_window(
        parent,
        SELECT_DISPLAY_WINDOW_WIDTH,
        SELECT_DISPLAY_WINDOW_HEIGHT,
        event_loop,
        "IronVNC Select Display",
    )
    .context("failed to spawn a display selection window")?;

    select_display_factory
        .create(display_select_window, displays)
        .context("failed to create a display selection window")
}

fn handle_select_display_event(
    mut select_display: &mut Option<Box<dyn SelectDisplay>>,
    select_display_factory: Option<&dyn SelectDisplayFactory>,
    window: &Window,
    event: SelectRemoteDisplayEvent,
    event_loop: &ActiveEventLoop,
) -> anyhow::Result<()> {
    match event {
        SelectRemoteDisplayEvent::Open(displays) => {
            if displays.len() != 1 {
                if let Some(select_display_factory) = select_display_factory {
                    *select_display = Some(spawn_select_display_window(
                        window,
                        event_loop,
                        select_display_factory,
                        displays,
                    )?);
                }
            } else {
                info!("No displays to select from");
            }
        }
        SelectRemoteDisplayEvent::Close => {
            if let Some(select_display) = &mut select_display {
                select_display.process_window_event(WindowEvent::CloseRequested)?;
            };
            *select_display = None;
        }
    }

    if let Some(select_display) = &mut select_display {
        select_display.poll_events()?
    }

    Ok(())
}

fn fill_region(regions: &[ImgRegion], dst: &mut [u32], width: usize) {
    for region in regions {
        for (dst_row, src_row) in dst
            .chunks_exact_mut(width)
            .skip(region.top())
            .zip(region.pixels().rows())
        {
            dst_row
                .iter_mut()
                .skip(region.left())
                .zip(src_row)
                .for_each(|(dst, src)| {
                    // Alpha is expected to be always 0.
                    // From softbuffer(https://docs.rs/softbuffer/latest/softbuffer/struct.Buffer.html) documentation:
                    //     Within each u32 the highest order 8 bits are to be set to 0.
                    //     The next highest order 8 bits are the red channel, then the green channel, and
                    //     then the blue channel in the lowest-order 8 bits. See the examples for
                    //     one way to build this format using bitwise operations.
                    //
                    //     Pixel format (u32):
                    //     00000000RRRRRRRRGGGGGGGGBBBBBBBB
                    //     0: Bit is 0 R: Red channel G: Green channel B: Blue channel

                    *dst = u32::from_be_bytes([0, src.r, src.g, src.b]);
                });
        }
    }
}

#[cfg(target_os = "macos")]
fn present_with_damaged_macos(
    dst: &mut softbuffer::Buffer<'_, Rc<Window>, Rc<Window>>,
    physical_size: PhysicalSize<usize>,
    regions: &[ImgRegion],
    backup_buffer: &mut Vec<u32>,
) {
    let len = physical_size.width * physical_size.height;
    if backup_buffer.len() != len {
        backup_buffer.clear();
        backup_buffer.resize(len, 0);
    }

    // If `age` is 0, then we need to redraw everything, as the content is undefined.
    // If `age` > 0, we can reuse the previous content of the buffer.
    if dst.age() == 0 {
        fill_region(regions, backup_buffer.as_mut(), physical_size.width);

        for (dst_row, src_row) in dst
            .as_mut()
            .chunks_exact_mut(physical_size.width)
            .zip(backup_buffer[..].chunks_exact(physical_size.width))
        {
            dst_row.copy_from_slice(src_row);
        }
    } else {
        fill_region(regions, backup_buffer.as_mut(), physical_size.width);
        fill_region(regions, dst.as_mut(), physical_size.width);
    }
}
