use std::num::NonZeroU32;

use anyhow::Context as _;
use ironvnc_input::{unicode_char_to_x11_keysym, KeySym};
use tap::prelude::*;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{self, Event, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopBuilder};
use winit::window::{Window, WindowBuilder};

use crate::handle::{FrontendHandle, RemoteEvent};
use crate::input_event::{UiEvent, UiEventCallback};
use crate::InputEvent;

type PressedUnicodeKey = std::collections::HashMap<event::ScanCode, KeySym>;

pub struct Frontend {
    pub window: Window,
    pub context: softbuffer::Context,
    event_loop: EventLoop<RemoteEvent>,
}

impl Frontend {
    pub fn init() -> anyhow::Result<Self> {
        let event_loop = EventLoopBuilder::<RemoteEvent>::with_user_event().build();

        let window = WindowBuilder::new()
            .with_title("IronVNC")
            .build(&event_loop)
            .context("unable to create winit Window")?;

        let context = unsafe { softbuffer::Context::new(&window) }
            .map_err(|e| anyhow::Error::msg(format!("unable to initialize softbuffer context: {e}")))?;

        Ok(Self {
            window,
            event_loop,
            context,
        })
    }

    pub fn handle(&self) -> FrontendHandle {
        FrontendHandle {
            proxy: self.event_loop.create_proxy(),
        }
    }

    pub fn run(self, input_callback: impl Into<UiEventCallback>) -> ! {
        run_impl(self, input_callback.into())
    }
}

fn get_window_logical_size(window: &Window) -> LogicalSize<u32> {
    let physical_size = window.inner_size();
    physical_size.to_logical(window.scale_factor())
}

fn run_impl(frontend: Frontend, mut input_callback: UiEventCallback) -> ! {
    let Frontend {
        window,
        event_loop,
        context,
    } = frontend;

    let mut surface = unsafe { softbuffer::Surface::new(&context, &window) }.expect("surface");

    let mut pending_keystroke = None;
    let mut pressed_unicode_keys: PressedUnicodeKey = Default::default();

    // Hide the native cursor when it is already rendered into the framebuffer.
    //
    // NOTE: UltraVNC, TightVNC and ARD servers are drawing the cursor into the framebuffer when the
    //     Cursor pseudo-encoding is not advertised. However, compositing the cursor into the
    //     framebuffer requires non-negligible extra work on server side and creates unnecessary
    //     network pressure. It’s also more obviously laggy than using the native cursor. As such,
    //     we should use the Cursor pseudo-encoding whenever possible.
    window.set_cursor_visible(false);

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent { window_id, event } if window_id == window.id() => match event {
                WindowEvent::Resized(physical_size) => {
                    let logical_size = LogicalSize::<u32>::from_physical(physical_size, window.scale_factor());
                    debug!(?physical_size, ?logical_size, "Resized");

                    input_callback.on_event(UiEvent::WindowResize {
                        width: logical_size.width,
                        height: logical_size.height,
                    });
                }
                WindowEvent::CloseRequested => {
                    control_flow.set_exit();
                }
                WindowEvent::DroppedFile(_) => {
                    // TODO(@CBenoit): File upload
                }
                WindowEvent::KeyboardInput { input, .. } => {
                    let is_down = input.state == event::ElementState::Pressed;

                    if let Some(key) = input.virtual_keycode.and_then(winit_vkcode_to_x11_keysym_special_keys) {
                        debug!(is_down, %key, "Received a special key event");
                        input_callback.on_event(InputEvent::Key { is_down, key });
                    } else {
                        let scancode = input.scancode;

                        if is_down {
                            debug!(scancode, "Registered scancode as pending keystroke");
                            pending_keystroke = Some(scancode);
                        } else if let Some(key) = pressed_unicode_keys.remove(&scancode) {
                            debug!(scancode, %key, "Removed Unicode character which was previously pressed");
                            input_callback.on_event(InputEvent::Key { is_down: false, key });
                        } else {
                            // In general, because the Unicode-to-keysym mapping failed
                            debug!(
                                scancode,
                                "Received a key released event, but there is no pressed unicode key for this scancode"
                            );
                        }
                    }
                }
                WindowEvent::ReceivedCharacter(unicode_character) => {
                    if let Some(scancode) = pending_keystroke.take() {
                        if let Some(key) = unicode_char_to_x11_keysym(unicode_character) {
                            debug!(?unicode_character, %key, "Received a unicode key event");
                            input_callback.on_event(InputEvent::Key { is_down: true, key });
                            pressed_unicode_keys
                                .insert(scancode, key)
                                .tap_some(|prev_key| warn!(%prev_key, %key, "Detected the same key as pressed twice"));
                        } else {
                            warn!(?unicode_character, "Unknown mapping for Unicode character");
                        }
                    } else {
                        debug!(
                            ?unicode_character,
                            "Received a Unicode character, but no keystroke was pending"
                        );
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
                                input_callback.on_event(InputEvent::MouseWheel {
                                    delta_line_x,
                                    delta_line_y,
                                });
                            }
                        }
                        event::MouseScrollDelta::PixelDelta(delta) => {
                            // NOTE(@CBenoit): I couldn’t test this code path, it’s pretty arbitrary and I’m not sure how well it works

                            const PIXELS_TO_LINE_SCALE: f64 = 1. / 50.;

                            if delta.x.abs() > 0.001 || delta.y.abs() > 0.001 {
                                input_callback.on_event(InputEvent::MouseWheel {
                                    delta_line_x: (delta.x * PIXELS_TO_LINE_SCALE) as f32,
                                    delta_line_y: (delta.y * PIXELS_TO_LINE_SCALE) as f32,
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
                        event::MouseButton::Other(native_button) => {
                            if let Some(button) = ironvnc_input::MouseButton::from_native_button(native_button) {
                                button
                            } else {
                                return;
                            }
                        }
                    };

                    let is_down = state == event::ElementState::Pressed;

                    input_callback.on_event(InputEvent::MouseButton { is_down, button });
                }
                _ => {}
            },
            Event::RedrawRequested(window_id) if window_id == window.id() => {
                trace!("RedrawRequested");
                input_callback.on_event(UiEvent::RedrawRequested);
            }
            Event::UserEvent(RemoteEvent::FramebufferUpdate(regions)) => {
                let logical_size = get_window_logical_size(&window);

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
                        .skip(usize::from(region.top))
                        .zip(region.img.rows())
                    {
                        // TODO(@CBenoit): if softbuffer allows us to work with &[u8] instead,
                        //     we can use `rgb::AsPixels` trait to get a nice performance boost
                        //     https://docs.rs/rgb/latest/rgb/trait.AsPixels.html
                        //     We need to stay tuned for softbuffer API updates.
                        //     Relevant issue: https://github.com/rust-windowing/softbuffer/issues/98

                        dst_row
                            .iter_mut()
                            .skip(usize::from(region.left))
                            .zip(src_row)
                            .for_each(|(dst, src)| {
                                *dst = u32::from_be_bytes([src.a, src.r, src.g, src.b]);
                            });
                    }
                }

                let damage_regions: Vec<softbuffer::Rect> = regions
                    .iter()
                    .map(|region| softbuffer::Rect {
                        x: u32::from(region.left),
                        y: u32::from(region.top),
                        width: NonZeroU32::new(u32::try_from(region.img.width()).unwrap()).unwrap(),
                        height: NonZeroU32::new(u32::try_from(region.img.height()).unwrap()).unwrap(),
                    })
                    .collect();

                dst.present_with_damage(damage_regions.as_slice())
                    .expect("buffer present");
            }
            Event::UserEvent(RemoteEvent::ConnectionFailure(error)) => {
                error!(error = format!("{error:#}"));
                // TODO(@CBenoit): check for IO_ERR and others
                control_flow.set_exit_with_code(proc_exit::sysexits::PROTOCOL_ERR.as_raw());
            }
            Event::UserEvent(RemoteEvent::Terminated(result)) => {
                let exit_code = match result {
                    Ok(()) => {
                        info!("Terminated gracefully");
                        proc_exit::sysexits::OK
                    }
                    Err(error) => {
                        error!(error = format!("{error:#}"));
                        proc_exit::sysexits::PROTOCOL_ERR
                    }
                };

                control_flow.set_exit_with_code(exit_code.as_raw());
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
            Event::UserEvent(RemoteEvent::Connected {
                framebuffer_width,
                framebuffer_height,
            }) => {
                window.set_resizable(false);
                window.set_inner_size(LogicalSize::new(framebuffer_width, framebuffer_height));
            }
            Event::LoopDestroyed => {
                input_callback.on_event(UiEvent::WindowClosed);
            }
            _ => {}
        }

        if input_callback.is_closed() {
            control_flow.set_exit();
        }
    })
}

/// Converts special keys to X11 keysym.
///
/// Note that this function only converts special keys. Use Unicode characters for the remaining.
fn winit_vkcode_to_x11_keysym_special_keys(vkcode: winit::event::VirtualKeyCode) -> Option<KeySym> {
    use winit::event::VirtualKeyCode::*;

    let keysym = match vkcode {
        Key1 => return None,
        Key2 => return None,
        Key3 => return None,
        Key4 => return None,
        Key5 => return None,
        Key6 => return None,
        Key7 => return None,
        Key8 => return None,
        Key9 => return None,
        Key0 => return None,
        A => return None,
        B => return None,
        C => return None,
        D => return None,
        E => return None,
        F => return None,
        G => return None,
        H => return None,
        I => return None,
        J => return None,
        K => return None,
        L => return None,
        M => return None,
        N => return None,
        O => return None,
        P => return None,
        Q => return None,
        R => return None,
        S => return None,
        T => return None,
        U => return None,
        V => return None,
        W => return None,
        X => return None,
        Y => return None,
        Z => return None,
        Escape => KeySym::XK_Escape,
        F1 => KeySym::XK_F1,
        F2 => KeySym::XK_F2,
        F3 => KeySym::XK_F3,
        F4 => KeySym::XK_F4,
        F5 => KeySym::XK_F5,
        F6 => KeySym::XK_F6,
        F7 => KeySym::XK_F7,
        F8 => KeySym::XK_F8,
        F9 => KeySym::XK_F9,
        F10 => KeySym::XK_F10,
        F11 => KeySym::XK_F11,
        F12 => KeySym::XK_F12,
        F13 => KeySym::XK_F13,
        F14 => KeySym::XK_F14,
        F15 => KeySym::XK_F15,
        F16 => KeySym::XK_F16,
        F17 => KeySym::XK_F17,
        F18 => KeySym::XK_F18,
        F19 => KeySym::XK_F19,
        F20 => KeySym::XK_F20,
        F21 => KeySym::XK_F21,
        F22 => KeySym::XK_F22,
        F23 => KeySym::XK_F23,
        F24 => KeySym::XK_F24,
        Snapshot => KeySym::XK_Sys_Req,
        Scroll => KeySym::XK_Scroll_Lock,
        Pause => KeySym::XK_Pause,
        Insert => KeySym::XK_Insert,
        Home => KeySym::XK_Home,
        Delete => KeySym::XK_Delete,
        End => KeySym::XK_End,
        PageDown => KeySym::XK_Page_Down,
        PageUp => KeySym::XK_Page_Up,
        Left => KeySym::XK_Left,
        Up => KeySym::XK_Up,
        Right => KeySym::XK_Right,
        Down => KeySym::XK_Down,
        Back => KeySym::XK_BackSpace,
        Return => KeySym::XK_Return,
        Space => KeySym::XK_space,
        Compose => KeySym::XK_Multi_key,
        Caret => KeySym::XK_caret,
        Numlock => KeySym::XK_Num_Lock,
        Numpad0 => return None,
        Numpad1 => return None,
        Numpad2 => return None,
        Numpad3 => return None,
        Numpad4 => return None,
        Numpad5 => return None,
        Numpad6 => return None,
        Numpad7 => return None,
        Numpad8 => return None,
        Numpad9 => return None,
        NumpadAdd => KeySym::XK_KP_Add,
        NumpadDivide => KeySym::XK_KP_Divide,
        NumpadDecimal => KeySym::XK_KP_Decimal,
        NumpadComma => KeySym::XK_KP_Decimal,
        NumpadEnter => KeySym::XK_KP_Enter,
        NumpadEquals => KeySym::XK_KP_Equal,
        NumpadMultiply => KeySym::XK_KP_Multiply,
        NumpadSubtract => KeySym::XK_KP_Subtract,
        AbntC1 => return None,
        AbntC2 => return None,
        Apostrophe => KeySym::XK_apostrophe,
        Apps => KeySym::XK_App,
        Asterisk => KeySym::XK_asterisk,
        At => KeySym::XK_at,
        Ax => return None,
        Backslash => KeySym::XK_backslash,
        Calculator => KeySym::XF86XK_Calculator,
        Capital => KeySym::XK_Caps_Lock,
        Colon => KeySym::XK_colon,
        Comma => KeySym::XK_comma,
        Convert => KeySym::XK_Henkan_Mode,
        Equals => KeySym::XK_equal,
        Grave => KeySym::XK_grave,
        Kana => KeySym::XK_Kana_Shift,
        Kanji => KeySym::XK_Kanji,
        LAlt => KeySym::XK_Alt_L,
        LBracket => KeySym::XK_leftanglebracket,
        LControl => KeySym::XK_Control_L,
        LShift => KeySym::XK_Shift_L,
        LWin => KeySym::XK_Win_L,
        Mail => KeySym::XF86XK_Mail,
        MediaSelect => KeySym::XF86XK_AudioMedia,
        MediaStop => KeySym::XF86XK_AudioPause,
        Minus => KeySym::XK_minus,
        Mute => KeySym::XF86XK_AudioMute,
        MyComputer => KeySym::XF86XK_MyComputer,
        NavigateForward => KeySym::XF86XK_Forward,
        NavigateBackward => KeySym::XF86XK_Back,
        NextTrack => KeySym::XF86XK_AudioNext,
        NoConvert => KeySym::XK_Muhenkan,
        OEM102 => return None,
        Period => KeySym::XK_period,
        PlayPause => KeySym::XF86XK_AudioPlay,
        Plus => KeySym::XK_plus,
        Power => KeySym::XF86XK_PowerOff,
        PrevTrack => KeySym::XF86XK_AudioPrev,
        RAlt => KeySym::XK_Alt_R,
        RBracket => KeySym::XK_bracketright,
        RControl => KeySym::XK_Control_R,
        RShift => KeySym::XK_Shift_R,
        RWin => KeySym::XK_Win_R,
        Semicolon => KeySym::XK_semicolon,
        Slash => KeySym::XK_slash,
        Sleep => KeySym::XF86XK_Sleep,
        Stop => KeySym::XF86XK_Stop,
        Sysrq => KeySym::XK_Sys_Req,
        Tab => KeySym::XK_Tab,
        Underline => KeySym::XK_ISO_Continuous_Underline,
        Unlabeled => return None,
        VolumeDown => KeySym::XF86XK_AudioLowerVolume,
        VolumeUp => KeySym::XF86XK_AudioRaiseVolume,
        Wake => KeySym::XF86XK_WakeUp,
        WebBack => KeySym::XF86XK_Back,
        WebFavorites => KeySym::XF86XK_Favorites,
        WebForward => KeySym::XF86XK_Forward,
        WebHome => KeySym::XF86XK_HomePage,
        WebRefresh => KeySym::XF86XK_Refresh,
        WebSearch => KeySym::XF86XK_Search,
        WebStop => KeySym::XF86XK_Stop,
        Yen => KeySym::XK_yen,
        Copy => KeySym::XF86XK_Copy,
        Paste => KeySym::XF86XK_Paste,
        Cut => KeySym::XF86XK_Cut,
    };

    Some(keysym)
}
