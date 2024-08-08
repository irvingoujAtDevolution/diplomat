use std::num::NonZeroU32;
use std::ops::Deref;
use std::rc::Rc;

use anyhow::Context as _;
use ironvnc_clipboard::CliprdrProxyTx;
use ironvnc_input::{Keysym, NO_SYMBOL};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{self, Event, KeyEvent, TouchPhase, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopBuilder, EventLoopWindowTarget};
use winit::keyboard::{Key, NativeKey};
pub use winit::raw_window_handle::RawWindowHandle;
use winit::window::{Window, WindowBuilder};

use crate::file_transfer_ui::{
    handle_file_transfer_ui_event, spawn_file_transfer_ui_window, FileTransferUIFactory, FileTransferWindow,
};
use crate::handle::{FrontendHandle, RemoteEvent};
use crate::input_event::{UiEvent, UiEventCallback};
use crate::window::{spawn_child_window, ChatFactory, SelectDisplayFactory};
use crate::{
    Chat, ChatRemoteEvent, ChatUiEvent, FileTransferUiEvent, InputEvent, RemoteDisplay, SelectDisplay,
    SelectRemoteDisplayEvent,
};

const MIN_LOGICAL_WIDTH: u32 = 128;
const MIN_LOGICAL_HEIGHT: u32 = 128;

const CHAT_WINDOW_WIDTH: u16 = 800;
const CHAT_WINDOW_HEIGHT: u16 = 600;
const SELECT_DISPLAY_WINDOW_WIDTH: u16 = 350;
const SELECT_DISPLAY_WINDOW_HEIGHT: u16 = 300;

pub struct Frontend {
    window: Rc<Window>,
    context: softbuffer::Context<Rc<Window>>,
    event_loop: EventLoop<RemoteEvent>,
    cliprdr_proxy_tx: Option<CliprdrProxyTx>,
    chat_factory: Option<Box<dyn ChatFactory>>,
    select_display_factory: Option<Box<dyn SelectDisplayFactory>>,
    file_transfer_ui_factory: Option<Box<dyn FileTransferUIFactory>>,
}

impl Frontend {
    pub fn init() -> anyhow::Result<Self> {
        let event_loop = EventLoopBuilder::<RemoteEvent>::with_user_event()
            .build()
            .context("failed to build winit EventLoop")?;

        let window = Rc::new(
            WindowBuilder::new()
                .with_title("IronVNC")
                .build(&event_loop)
                .context("unable to create winit Window")?,
        );

        let context = softbuffer::Context::new(window.clone())
            .map_err(|e| anyhow::Error::msg(format!("unable to initialize softbuffer context: {e}")))?;

        Ok(Self {
            window,
            event_loop,
            context,
            cliprdr_proxy_tx: None,
            chat_factory: None,
            select_display_factory: None,
            file_transfer_ui_factory: None,
        })
    }

    pub fn handle(&self) -> FrontendHandle {
        FrontendHandle::new(self.event_loop.create_proxy(), self.cliprdr_proxy_tx.clone())
    }

    pub fn set_cliprdr_proxy_tx(&mut self, proxy: CliprdrProxyTx) {
        self.cliprdr_proxy_tx = Some(proxy);
    }

    pub fn set_chat_factory(&mut self, chat_factory: Box<dyn ChatFactory>) {
        self.chat_factory = Some(chat_factory);
    }

    pub fn set_select_display_factory(&mut self, select_display_factory: Box<dyn SelectDisplayFactory>) {
        self.select_display_factory = Some(select_display_factory);
    }

    pub fn set_file_transfer_ui_factory(&mut self, file_transfer_ui_factory: Box<dyn FileTransferUIFactory>) {
        self.file_transfer_ui_factory = Some(file_transfer_ui_factory);
    }

    pub fn raw_window_handle(&self) -> anyhow::Result<RawWindowHandle> {
        use winit::raw_window_handle::HasWindowHandle;
        let handle = self.window.window_handle()?.as_raw();
        Ok(handle)
    }

    pub fn run(self, input_callback: impl Into<UiEventCallback>, cursor_visible: bool) -> anyhow::Result<()> {
        run_impl(self, input_callback.into(), cursor_visible)
    }
}

fn get_window_logical_size(window: &Window) -> LogicalSize<u32> {
    let physical_size = window.inner_size();
    physical_size.to_logical(window.scale_factor())
}

fn run_impl(frontend: Frontend, mut input_callback: UiEventCallback, cursor_visible: bool) -> anyhow::Result<()> {
    let Frontend {
        window,
        event_loop,
        context,
        cliprdr_proxy_tx,
        chat_factory,
        select_display_factory,
        file_transfer_ui_factory,
    } = frontend;

    let mut surface = softbuffer::Surface::new(&context, window.clone()).expect("surface");

    let mut chat = None;
    let mut select_display: Option<Box<dyn SelectDisplay>> = None;
    let mut file_transfer_ui: Option<Box<dyn FileTransferWindow>> = None;

    window.set_cursor_visible(cursor_visible);
    window.set_resizable(false);

    let mut exit_result = Ok(());
    let exit_result_ref = &mut exit_result;

    event_loop.run(move |event, elwt| {
        elwt.set_control_flow(ControlFlow::Wait);

        match event {
            Event::WindowEvent { window_id, event } if window_id == window.id() => match event {
                WindowEvent::Resized(physical_size) => {
                    // NOTE: UI may send spurious WindowResize events after `window.request_inner_size()`.

                    let logical_size = LogicalSize::<u32>::from_physical(physical_size, window.scale_factor());
                    debug!(?physical_size, ?logical_size, "Resized");

                    let width: u16 = logical_size.width.try_into().unwrap();
                    let height: u16 = logical_size.height.try_into().unwrap();

                    reconfigure_window_min_max(window.deref());

                    input_callback.on_event(UiEvent::WindowResize { width, height });
                }
                WindowEvent::CloseRequested => elwt.exit(),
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
                                if key == Keysym::F1 && chat.is_none() {
                                    if let Some(chat_factory) = chat_factory.as_ref() {
                                        match spawn_chat_window(&window, elwt, chat_factory.as_ref()) {
                                            Ok(spawned_chat) => {
                                                chat = Some(spawned_chat);
                                                input_callback.on_event(ChatUiEvent::Open);
                                            }
                                            Err(err) => {
                                                *exit_result_ref = Err(err);
                                            }
                                        }
                                    }
                                } else if key == Keysym::F2 && select_display.is_none() {
                                    input_callback.on_event(UiEvent::SelectDisplaysRequested);
                                } else if key == Keysym::F3 && file_transfer_ui.is_none() {
                                    if let Some(file_transfer_ui_factory) = file_transfer_ui_factory.as_ref() {
                                        match spawn_file_transfer_ui_window(
                                            &window,
                                            elwt,
                                            file_transfer_ui_factory.as_ref(),
                                        ) {
                                            Ok(spawned_file_transfer_ui) => {
                                                file_transfer_ui = Some(spawned_file_transfer_ui);
                                                input_callback
                                                    .on_event(UiEvent::FileTransferUI(FileTransferUiEvent::Open));
                                                input_callback
                                                    .on_event(UiEvent::FileTransferUI(FileTransferUiEvent::ListDrives))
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
                                let key = Keysym::from_char(character);
                                if key != NO_SYMBOL {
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

                                input_callback.on_event(InputEvent::MouseWheelPixel {
                                    delta_pixel_x: delta.x as f32,
                                    delta_pixel_y: delta.y as f32,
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
            },
            Event::WindowEvent { window_id, event }
                if chat.as_ref().is_some_and(|chat| window_id == chat.window_id()) =>
            {
                let chat_app = chat
                    .as_mut()
                    .expect("should be safe to unwrap() since we checked that chat isn't None above");

                let resl = if event == WindowEvent::CloseRequested {
                    let resl = chat_app.process_window_event(event);
                    input_callback.on_event(ChatUiEvent::Close);
                    chat = None;
                    resl
                } else {
                    chat_app.process_window_event(event)
                };

                if let Err(err) = resl {
                    *exit_result_ref = Err(err);
                }
            }
            Event::WindowEvent { window_id, event }
                if select_display
                    .as_ref()
                    .is_some_and(|select_display| window_id == select_display.window_id()) =>
            {
                let select_display_app = select_display
                    .as_mut()
                    .expect("should be safe to unwrap() since we checked that chat isn't None above");

                let resl = if event == WindowEvent::CloseRequested {
                    let resl = select_display_app.process_window_event(event);
                    select_display = None;
                    resl
                } else {
                    select_display_app.process_window_event(event)
                };

                if let Err(err) = resl {
                    *exit_result_ref = Err(err);
                }
            }
            Event::WindowEvent { window_id, event }
                if file_transfer_ui
                    .as_ref()
                    .is_some_and(|file_transfer_ui| window_id == file_transfer_ui.window_id()) =>
            {
                let file_transfer_ui_app = file_transfer_ui
                    .as_mut()
                    .expect("should be safe to unwrap() since we checked that chat isn't None above");

                let resl = if event == WindowEvent::CloseRequested {
                    let resl = file_transfer_ui_app.process_window_event(event);
                    input_callback.on_event(UiEvent::FileTransferUI(FileTransferUiEvent::Close));
                    file_transfer_ui = None;
                    resl
                } else {
                    file_transfer_ui_app.process_window_event(event)
                };

                if let Err(err) = resl {
                    *exit_result_ref = Err(err);
                }
            }
            Event::UserEvent(RemoteEvent::FramebufferUpdate(regions)) => {
                let logical_size = get_window_logical_size(&window);

                // We can have width and height equal 0 if window is minimized.
                if logical_size.width == 0 || logical_size.height == 0 {
                    return;
                }

                surface
                    .resize(
                        NonZeroU32::new(logical_size.width).unwrap(),
                        NonZeroU32::new(logical_size.height).unwrap(),
                    )
                    .unwrap();

                let mut dst = surface.buffer_mut().expect("surface buffer");

                // NOTE: Since softbuffer is using u32, we really mean the width, not the stride
                let surface_width = usize::try_from(logical_size.width).unwrap();

                for region in &regions {
                    for (dst_row, src_row) in dst
                        .chunks_exact_mut(surface_width)
                        .skip(region.top())
                        .zip(region.pixels().rows())
                    {
                        // TODO(@CBenoit): if softbuffer allows us to work with &[u8] instead,
                        //     we can use `rgb::AsPixels` trait to get a nice performance boost
                        //     https://docs.rs/rgb/latest/rgb/trait.AsPixels.html
                        //     We need to stay tuned for softbuffer API updates.
                        //     Relevant issue: https://github.com/rust-windowing/softbuffer/issues/98
                        // See also: https://github.com/Devolutions/IronVNC/pull/212#discussion_r1418026517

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

                let damage_regions: Vec<softbuffer::Rect> = regions
                    .iter()
                    .map(|region| softbuffer::Rect {
                        x: u32::try_from(region.left()).unwrap(),
                        y: u32::try_from(region.top()).unwrap(),
                        width: NonZeroU32::new(u32::try_from(region.width()).unwrap()).unwrap(),
                        height: NonZeroU32::new(u32::try_from(region.height()).unwrap()).unwrap(),
                    })
                    .collect();

                // Notify winit that we’re about to submit buffer to the windowing system
                window.pre_present_notify();

                // Present the buffer, actually drawing into the window
                dst.present_with_damage(damage_regions.as_slice())
                    .expect("buffer present");
            }
            Event::UserEvent(RemoteEvent::ConnectionFailure(error)) => {
                *exit_result_ref = Err(error);
                elwt.exit();
            }
            Event::UserEvent(RemoteEvent::Terminated(result)) => {
                *exit_result_ref = result;
                elwt.exit();
            }
            Event::UserEvent(RemoteEvent::PointerHidden) => {
                window.set_cursor_visible(false);
            }
            Event::UserEvent(RemoteEvent::PointerDefault) => {
                window.set_cursor_visible(true);
            }
            Event::UserEvent(RemoteEvent::PointerPosition { x, y }) => {
                if let Err(error) = window.set_cursor_position(LogicalPosition::new(x, y)) {
                    warn!(%error, "Failed to set cursor position");
                }
            }
            Event::UserEvent(RemoteEvent::WindowResizable(resizable)) => {
                window.set_resizable(resizable);
            }
            Event::UserEvent(RemoteEvent::ResolutionChange { width, height }) => {
                let current_logical_size =
                    LogicalSize::<u32>::from_physical(window.inner_size(), window.scale_factor());

                let width = width.try_into().expect("width won't exceed u32::MAX (4294967295)");
                let height = height.try_into().expect("height won't exceed u32::MAX (4294967295)");
                let new_logical_size = LogicalSize::new(width, height);

                // Do nothing if the current size is identical.
                if new_logical_size != current_logical_size {
                    let _ = window.request_inner_size(new_logical_size);

                    surface
                        .resize(NonZeroU32::new(width).unwrap(), NonZeroU32::new(height).unwrap())
                        .unwrap();

                    reconfigure_window_min_max(window.deref());
                }
            }
            Event::UserEvent(RemoteEvent::Connected {
                framebuffer_width,
                framebuffer_height,
            }) => {
                let _ = window.request_inner_size(LogicalSize::new(framebuffer_width, framebuffer_height));
            }
            Event::UserEvent(RemoteEvent::Chat(event)) => {
                if let Err(err) = handle_chat_event(
                    &mut chat,
                    event,
                    chat_factory.as_deref(),
                    &mut input_callback,
                    window.deref(),
                    elwt,
                ) {
                    *exit_result_ref = Err(err);
                }
            }
            Event::UserEvent(RemoteEvent::SelectDisplay(event)) => {
                if let Err(err) = handle_select_display_event(
                    &mut select_display,
                    select_display_factory.as_deref(),
                    window.deref(),
                    event,
                    elwt,
                ) {
                    *exit_result_ref = Err(err);
                }
            }
            Event::UserEvent(RemoteEvent::FileTransfer(event)) => {
                if let Err(err) = handle_file_transfer_ui_event(&mut file_transfer_ui, event) {
                    *exit_result_ref = Err(err);
                }
            }
            Event::LoopExiting => {
                if let Some(cliprdr_proxy) = &cliprdr_proxy_tx {
                    cliprdr_proxy.send_terminate();
                }
                input_callback.on_event(UiEvent::WindowClosed);
            }
            _ => {}
        }

        if let Some(chat) = chat.as_mut() {
            if let Err(err) = chat.poll_events() {
                *exit_result_ref = Err(err);
            }
        }

        if let Some(select_display) = select_display.as_mut() {
            if let Err(err) = select_display.poll_events() {
                *exit_result_ref = Err(err);
            }
        }

        if let Some(file_transfer_ui) = file_transfer_ui.as_mut() {
            if let Err(err) = file_transfer_ui.poll_events() {
                *exit_result_ref = Err(err);
            }
        }

        if input_callback.is_closed() {
            elwt.exit()
        }
    })?;

    exit_result
        .inspect(|()| info!("Terminated gracefully"))
        .inspect_err(|error| error!(error = format!("{error:#}")))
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
        NamedKey::Tab => Keysym::Tab,
        NamedKey::Clear => Keysym::Clear,
        NamedKey::Enter => Keysym::Return,
        NamedKey::Pause => Keysym::Pause,
        NamedKey::ScrollLock => Keysym::Scroll_Lock,
        NamedKey::PrintScreen => Keysym::Sys_Req,
        NamedKey::Escape => Keysym::Escape,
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
        NamedKey::Home => Keysym::Home,
        NamedKey::ArrowLeft => Keysym::Left,
        NamedKey::ArrowUp => Keysym::Up,
        NamedKey::ArrowRight => Keysym::Right,
        NamedKey::ArrowDown => Keysym::Down,
        NamedKey::PageUp => Keysym::Page_Up,
        NamedKey::PageDown => Keysym::Page_Down,
        NamedKey::End => Keysym::End,
        NamedKey::Select => Keysym::Select,
        NamedKey::Execute => Keysym::Execute,
        NamedKey::Insert => Keysym::Insert,
        NamedKey::Undo => Keysym::Undo,
        NamedKey::Redo => Keysym::Redo,
        NamedKey::ContextMenu => Keysym::Menu,
        NamedKey::Find => Keysym::Find,
        NamedKey::Cancel => Keysym::Cancel,
        NamedKey::Help => Keysym::Help,
        NamedKey::ModeChange => Keysym::Mode_switch,
        NamedKey::NumLock => Keysym::Num_Lock,
        NamedKey::F1 => Keysym::F1,
        NamedKey::F2 => Keysym::F2,
        NamedKey::F3 => Keysym::F3,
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
        window.set_min_inner_size(Some(LogicalSize::new(MIN_LOGICAL_WIDTH, MIN_LOGICAL_HEIGHT)));
    }
}

fn spawn_chat_window(
    parent: &Window,
    elwt: &EventLoopWindowTarget<RemoteEvent>,
    chat_factory: &dyn ChatFactory,
) -> anyhow::Result<Box<dyn Chat>> {
    let chat_window = spawn_child_window(parent, CHAT_WINDOW_WIDTH, CHAT_WINDOW_HEIGHT, elwt, "IronVNC Chat")
        .context("failed to spawn a chat window")?;

    chat_factory.create(chat_window).context("failed to create a chat")
}

fn handle_chat_event(
    mut chat: &mut Option<Box<dyn Chat>>,
    event: ChatRemoteEvent,
    chat_factory: Option<&dyn ChatFactory>,
    input_callback: &mut UiEventCallback,
    window: &Window,
    elwt: &EventLoopWindowTarget<RemoteEvent>,
) -> anyhow::Result<()> {
    match event {
        ChatRemoteEvent::Open => {
            if let Some(chat_factory) = chat_factory {
                *chat = Some(spawn_chat_window(window, elwt, chat_factory)?);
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

    Ok(())
}

fn spawn_select_display_window(
    parent: &Window,
    elwt: &EventLoopWindowTarget<RemoteEvent>,
    select_display_factory: &dyn SelectDisplayFactory,
    displays: Vec<(u32, RemoteDisplay)>,
) -> anyhow::Result<Box<dyn SelectDisplay>> {
    let display_select_window = spawn_child_window(
        parent,
        SELECT_DISPLAY_WINDOW_WIDTH,
        SELECT_DISPLAY_WINDOW_HEIGHT,
        elwt,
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
    elwt: &EventLoopWindowTarget<RemoteEvent>,
) -> anyhow::Result<()> {
    match event {
        SelectRemoteDisplayEvent::Open(displays) => {
            if displays.len() != 1 {
                if let Some(select_display_factory) = select_display_factory {
                    *select_display = Some(spawn_select_display_window(
                        window,
                        elwt,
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

    Ok(())
}
