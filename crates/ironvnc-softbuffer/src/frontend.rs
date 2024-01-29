use std::num::NonZeroU32;
use std::rc::Rc;

use anyhow::Context as _;
use ironvnc_clipboard::CliprdrProxyTx;
use ironvnc_input::{unicode_char_to_x11_keysym, KeySym};
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{self, Event, KeyEvent, TouchPhase, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopBuilder};
use winit::keyboard::{Key, NativeKey};
pub use winit::raw_window_handle::RawWindowHandle;
use winit::window::{Window, WindowBuilder};

use crate::handle::{FrontendHandle, RemoteEvent};
use crate::input_event::{UiEvent, UiEventCallback};
use crate::InputEvent;

const MIN_LOGICAL_WIDTH: u32 = 128;
const MIN_LOGICAL_HEIGHT: u32 = 128;

pub struct Frontend {
    window: Rc<Window>,
    context: softbuffer::Context<Rc<Window>>,
    event_loop: EventLoop<RemoteEvent>,
    cliprdr_proxy_tx: Option<CliprdrProxyTx>,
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
        })
    }

    pub fn handle(&self) -> FrontendHandle {
        FrontendHandle::new(self.event_loop.create_proxy(), self.cliprdr_proxy_tx.clone())
    }

    pub fn set_cliprdr_proxy_tx(&mut self, proxy: CliprdrProxyTx) {
        self.cliprdr_proxy_tx = Some(proxy);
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
    } = frontend;

    let mut surface = softbuffer::Surface::new(&context, window.clone()).expect("surface");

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

                    // Set the max and min window sizes so the user can resize within the range.
                    // Otherwise even if `window.set_resizable(true)` has been called, the user wouldn't be able to resize
                    // as `winit` have max_inner_size equal to min_inner_size by default (confirmed on Wayland), so the resize range is 0.
                    if let Some(monitor) = window.current_monitor() {
                        window.set_max_inner_size(Some(monitor.size()));
                        window.set_min_inner_size(Some(LogicalSize::new(MIN_LOGICAL_WIDTH, MIN_LOGICAL_HEIGHT)));
                    }

                    input_callback.on_event(UiEvent::WindowResize { width, height });
                }
                WindowEvent::CloseRequested => elwt.exit(),
                WindowEvent::DroppedFile(_) => {
                    // TODO(#108): File upload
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
                                debug!(is_down, ?named, %key, "Received a special key event");
                                input_callback.on_event(InputEvent::Key { is_down, key });
                            } else {
                                debug!("Cannot map {named:?} special key to X11 one");
                            }
                        }
                        Key::Character(unicode_characters) => {
                            unicode_characters.chars().for_each(|character| {
                                if let Some(key) = unicode_char_to_x11_keysym(character) {
                                    debug!(is_down, ?unicode_characters, %key, "Received a unicode key event");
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
                                let key = KeySym::from_u32(key);
                                debug!(is_down, %key, "Received a native XKB event");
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

                // don't resize if we already have the needed size
                if new_logical_size != current_logical_size {
                    let _ = window.request_inner_size(new_logical_size);

                    surface
                        .resize(NonZeroU32::new(width).unwrap(), NonZeroU32::new(height).unwrap())
                        .unwrap();
                }
            }
            Event::UserEvent(RemoteEvent::Connected {
                framebuffer_width,
                framebuffer_height,
            }) => {
                let _ = window.request_inner_size(LogicalSize::new(framebuffer_width, framebuffer_height));
            }
            Event::LoopExiting => {
                if let Some(cliprdr_proxy) = &cliprdr_proxy_tx {
                    cliprdr_proxy.send_terminate();
                }
                input_callback.on_event(UiEvent::WindowClosed);
            }
            _ => {}
        }

        if input_callback.is_closed() {
            elwt.exit()
        }
    })?;

    // NOTE: the 11 lines below could be written as 3 lines:
    // ```
    // result
    //     .inspect(|()| info!("Terminated gracefully"))
    //     .inspect_err(|error| error!(error = format!("{error:#}")))
    // ```
    // Just waiting for https://github.com/rust-lang/rust/issues/91345

    // Log the result
    match &exit_result {
        Ok(()) => {
            info!("Terminated gracefully");
        }
        Err(error) => {
            error!(error = format!("{error:#}"));
        }
    };

    exit_result
}

/// Converts named keys to X11 keysym.
///
/// Note that this function only converts special keys. Use Unicode characters for the remaining.
fn winit_named_key_to_x11_keysym_special_keys(
    named_key: winit::keyboard::NamedKey,
    location: winit::keyboard::KeyLocation,
) -> Option<KeySym> {
    use winit::keyboard::{KeyLocation, NamedKey};

    let keysym = match named_key {
        NamedKey::Backspace => KeySym::XK_BackSpace,
        NamedKey::Tab => KeySym::XK_Tab,
        NamedKey::Clear => KeySym::XK_Clear,
        NamedKey::Enter => KeySym::XK_Return,
        NamedKey::Pause => KeySym::XK_Pause,
        NamedKey::ScrollLock => KeySym::XK_Scroll_Lock,
        NamedKey::PrintScreen => KeySym::XK_Sys_Req,
        NamedKey::Escape => KeySym::XK_Escape,
        NamedKey::Delete => KeySym::XK_Delete,
        NamedKey::Compose => KeySym::XK_Multi_key,
        NamedKey::CodeInput => KeySym::XK_Codeinput,
        NamedKey::SingleCandidate => KeySym::XK_SingleCandidate,
        NamedKey::AllCandidates => KeySym::XK_MultipleCandidate,
        NamedKey::PreviousCandidate => KeySym::XK_PreviousCandidate,
        NamedKey::KanjiMode => KeySym::XK_Kanji,
        NamedKey::NonConvert => KeySym::XK_Muhenkan,
        NamedKey::Convert => KeySym::XK_Henkan_Mode,
        NamedKey::Romaji => KeySym::XK_Romaji,
        NamedKey::Hiragana => KeySym::XK_Hiragana,
        NamedKey::HiraganaKatakana => KeySym::XK_Hiragana_Katakana,
        NamedKey::Zenkaku => KeySym::XK_Zenkaku,
        NamedKey::Hankaku => KeySym::XK_Hankaku,
        NamedKey::ZenkakuHankaku => KeySym::XK_Zenkaku_Hankaku,
        NamedKey::KanaMode => KeySym::XK_Kana_Lock,
        NamedKey::Alphanumeric => KeySym::XK_Eisu_Shift,
        NamedKey::Home => KeySym::XK_Home,
        NamedKey::ArrowLeft => KeySym::XK_Left,
        NamedKey::ArrowUp => KeySym::XK_Up,
        NamedKey::ArrowRight => KeySym::XK_Right,
        NamedKey::ArrowDown => KeySym::XK_Down,
        NamedKey::PageUp => KeySym::XK_Page_Up,
        NamedKey::PageDown => KeySym::XK_Page_Down,
        NamedKey::End => KeySym::XK_End,
        NamedKey::Select => KeySym::XK_Select,
        NamedKey::Execute => KeySym::XK_Execute,
        NamedKey::Insert => KeySym::XK_Insert,
        NamedKey::Undo => KeySym::XK_Undo,
        NamedKey::Redo => KeySym::XK_Redo,
        NamedKey::ContextMenu => KeySym::XK_Menu,
        NamedKey::Find => KeySym::XK_Find,
        NamedKey::Cancel => KeySym::XK_Cancel,
        NamedKey::Help => KeySym::XK_Help,
        NamedKey::ModeChange => KeySym::XK_Mode_switch,
        NamedKey::NumLock => KeySym::XK_Num_Lock,
        NamedKey::F1 => KeySym::XK_F1,
        NamedKey::F2 => KeySym::XK_F2,
        NamedKey::F3 => KeySym::XK_F3,
        NamedKey::F4 => KeySym::XK_F4,
        NamedKey::F5 => KeySym::XK_F5,
        NamedKey::F6 => KeySym::XK_F6,
        NamedKey::F7 => KeySym::XK_F7,
        NamedKey::F8 => KeySym::XK_F8,
        NamedKey::F9 => KeySym::XK_F9,
        NamedKey::F10 => KeySym::XK_F10,
        NamedKey::F11 => KeySym::XK_F11,
        NamedKey::F12 => KeySym::XK_F12,
        NamedKey::F13 => KeySym::XK_F13,
        NamedKey::F14 => KeySym::XK_F14,
        NamedKey::F15 => KeySym::XK_F15,
        NamedKey::F16 => KeySym::XK_F16,
        NamedKey::F17 => KeySym::XK_F17,
        NamedKey::F18 => KeySym::XK_F18,
        NamedKey::F19 => KeySym::XK_F19,
        NamedKey::F20 => KeySym::XK_F20,
        NamedKey::F21 => KeySym::XK_F21,
        NamedKey::F22 => KeySym::XK_F22,
        NamedKey::F23 => KeySym::XK_F23,
        NamedKey::F24 => KeySym::XK_F24,
        NamedKey::F25 => KeySym::XK_F25,
        NamedKey::F26 => KeySym::XK_F26,
        NamedKey::F27 => KeySym::XK_F27,
        NamedKey::F28 => KeySym::XK_F28,
        NamedKey::F29 => KeySym::XK_F29,
        NamedKey::F30 => KeySym::XK_F30,
        NamedKey::F31 => KeySym::XK_F31,
        NamedKey::F32 => KeySym::XK_F32,
        NamedKey::F33 => KeySym::XK_F33,
        NamedKey::F34 => KeySym::XK_F34,
        NamedKey::F35 => KeySym::XK_F35,
        NamedKey::Shift if location == KeyLocation::Left => KeySym::XK_Shift_L,
        NamedKey::Shift if location == KeyLocation::Right => KeySym::XK_Shift_R,
        NamedKey::Control if location == KeyLocation::Left => KeySym::XK_Control_L,
        NamedKey::Control if location == KeyLocation::Right => KeySym::XK_Control_R,
        NamedKey::CapsLock => KeySym::XK_Caps_Lock,
        NamedKey::Alt if location == KeyLocation::Left => KeySym::XK_Alt_L,
        NamedKey::Alt if location == KeyLocation::Right => KeySym::XK_Alt_R,
        NamedKey::Super if location == KeyLocation::Left => KeySym::XK_Super_L,
        NamedKey::Super if location == KeyLocation::Right => KeySym::XK_Super_R,
        NamedKey::Hyper if location == KeyLocation::Left => KeySym::XK_Hyper_L,
        NamedKey::Hyper if location == KeyLocation::Right => KeySym::XK_Hyper_R,
        NamedKey::AltGraph => KeySym::XK_ISO_Level3_Shift,
        NamedKey::GroupNext => KeySym::XK_ISO_Next_Group,
        NamedKey::GroupPrevious => KeySym::XK_ISO_Prev_Group,
        NamedKey::GroupFirst => KeySym::XK_ISO_First_Group,
        NamedKey::GroupLast => KeySym::XK_ISO_Last_Group,
        NamedKey::EraseEof => KeySym::XK_3270_EraseEOF,
        NamedKey::Attn => KeySym::XK_3270_Attn,
        NamedKey::Play => KeySym::XK_3270_Play,
        NamedKey::ExSel => KeySym::XK_3270_ExSelect,
        NamedKey::CrSel => KeySym::XK_3270_CursorSelect,
        NamedKey::Space => KeySym::XK_space,
        NamedKey::BrightnessUp => KeySym::XF86XK_MonBrightnessUp,
        NamedKey::BrightnessDown => KeySym::XF86XK_MonBrightnessDown,
        NamedKey::Standby => KeySym::XF86XK_Standby,
        NamedKey::AudioVolumeDown => KeySym::XF86XK_AudioLowerVolume,
        NamedKey::AudioVolumeUp => KeySym::XF86XK_AudioRaiseVolume,
        NamedKey::MediaPlay => KeySym::XF86XK_AudioPlay,
        NamedKey::MediaStop => KeySym::XF86XK_AudioStop,
        NamedKey::MediaTrackPrevious => KeySym::XF86XK_AudioPrev,
        NamedKey::MediaTrackNext => KeySym::XF86XK_AudioNext,
        NamedKey::BrowserHome => KeySym::XF86XK_HomePage,
        NamedKey::LaunchMail => KeySym::XF86XK_Mail,
        NamedKey::BrowserSearch => KeySym::XF86XK_Search,
        NamedKey::MediaRecord => KeySym::XF86XK_AudioRecord,
        NamedKey::LaunchApplication2 => KeySym::XF86XK_Calculator,
        NamedKey::LaunchCalendar => KeySym::XF86XK_Calendar,
        NamedKey::Power => KeySym::XF86XK_PowerDown,
        NamedKey::BrowserBack => KeySym::XF86XK_Back,
        NamedKey::BrowserForward => KeySym::XF86XK_Forward,
        NamedKey::BrowserRefresh => KeySym::XF86XK_Refresh,
        NamedKey::WakeUp => KeySym::XF86XK_WakeUp,
        NamedKey::Eject => KeySym::XF86XK_Eject,
        NamedKey::LaunchScreenSaver => KeySym::XF86XK_ScreenSaver,
        NamedKey::LaunchWebBrowser => KeySym::XF86XK_WWW,
        NamedKey::BrowserFavorites => KeySym::XF86XK_Favorites,
        NamedKey::MediaPause => KeySym::XF86XK_AudioPause,
        NamedKey::LaunchApplication1 => KeySym::XF86XK_MyComputer,
        NamedKey::MediaRewind => KeySym::XF86XK_AudioRewind,
        NamedKey::Close => KeySym::XF86XK_Close,
        NamedKey::Copy => KeySym::XF86XK_Copy,
        NamedKey::Cut => KeySym::XF86XK_Cut,
        NamedKey::LaunchSpreadsheet => KeySym::XF86XK_Excel,
        NamedKey::LogOff => KeySym::XF86XK_LogOff,
        NamedKey::New => KeySym::XF86XK_New,
        NamedKey::Open => KeySym::XF86XK_Open,
        NamedKey::Paste => KeySym::XF86XK_Paste,
        NamedKey::LaunchPhone => KeySym::XF86XK_Phone,
        NamedKey::MailReply => KeySym::XF86XK_Reply,
        NamedKey::Save => KeySym::XF86XK_Save,
        NamedKey::MailSend => KeySym::XF86XK_Send,
        NamedKey::SpellCheck => KeySym::XF86XK_Spell,
        NamedKey::SplitScreenToggle => KeySym::XF86XK_SplitScreen,
        NamedKey::LaunchMediaPlayer => KeySym::XF86XK_Video,
        NamedKey::LaunchWordProcessor => KeySym::XF86XK_Word,
        NamedKey::ZoomIn => KeySym::XF86XK_ZoomIn,
        NamedKey::ZoomOut => KeySym::XF86XK_ZoomOut,
        NamedKey::LaunchWebCam => KeySym::XF86XK_WebCam,
        NamedKey::MailForward => KeySym::XF86XK_MailForward,
        NamedKey::LaunchMusicPlayer => KeySym::XF86XK_Music,
        NamedKey::MediaFastForward => KeySym::XF86XK_AudioForward,
        NamedKey::RandomToggle => KeySym::XF86XK_AudioRandomPlay,
        NamedKey::Subtitle => KeySym::XF86XK_Subtitle,
        NamedKey::MediaAudioTrack => KeySym::XF86XK_AudioCycleTrack,
        NamedKey::Hibernate => KeySym::XF86XK_Hibernate,
        NamedKey::AudioVolumeMute => KeySym::XF86XK_AudioMute,
        NamedKey::VideoModeNext => KeySym::XF86XK_Next_VMode,
        _ => return None,
    };

    Some(keysym)
}
