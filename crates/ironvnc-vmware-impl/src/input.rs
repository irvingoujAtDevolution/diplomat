use bitflags::bitflags;
use ironvnc_input::{Keysym, MouseButton};

/// Vmrc key codes.
///
/// NativeSession reference: https://github.com/Devolutions/NativeSessions/blob/b077184a79d2a5938bcc3004cdc4f4871ea028ff/Protocols/Vnc/Devolutions.Vnc.Shared/Vmrc/Keyboard.cs#L3-L215
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VmrcKeyboard(u32);

impl VmrcKeyboard {
    pub const VK_ESCAPE: Self = Self(0x001);
    pub const VK_1_KEY: Self = Self(0x002);
    pub const VK_2_KEY: Self = Self(0x003);
    pub const VK_3_KEY: Self = Self(0x004);
    pub const VK_4_KEY: Self = Self(0x005);
    pub const VK_5_KEY: Self = Self(0x006);
    pub const VK_6_KEY: Self = Self(0x007);
    pub const VK_7_KEY: Self = Self(0x008);
    pub const VK_8_KEY: Self = Self(0x009);
    pub const VK_9_KEY: Self = Self(0x00A);
    pub const VK_0_KEY: Self = Self(0x00B);
    pub const VK_OEM_MINUS: Self = Self(0x00C);
    pub const VK_OEM_PLUS: Self = Self(0x00D);
    pub const VK_BACKSPACE: Self = Self(0x00E);
    pub const VK_TAB: Self = Self(0x00F);
    pub const VK_Q_KEY: Self = Self(0x010);
    pub const VK_W_KEY: Self = Self(0x011);
    pub const VK_E_KEY: Self = Self(0x012);
    pub const VK_R_KEY: Self = Self(0x013);
    pub const VK_T_KEY: Self = Self(0x014);
    pub const VK_Y_KEY: Self = Self(0x015);
    pub const VK_U_KEY: Self = Self(0x016);
    pub const VK_I_KEY: Self = Self(0x017);
    pub const VK_O_KEY: Self = Self(0x018);
    pub const VK_P_KEY: Self = Self(0x019);
    pub const VK_OEM_4: Self = Self(0x01A);
    pub const VK_OEM_6: Self = Self(0x01B);
    pub const VK_ENTER: Self = Self(0x01C);
    pub const VK_CONTROL_L: Self = Self(0x01D);
    pub const VK_A_KEY: Self = Self(0x01E);
    pub const VK_S_KEY: Self = Self(0x01F);
    pub const VK_D_KEY: Self = Self(0x020);
    pub const VK_F_KEY: Self = Self(0x021);
    pub const VK_G_KEY: Self = Self(0x022);
    pub const VK_H_KEY: Self = Self(0x023);
    pub const VK_J_KEY: Self = Self(0x024);
    pub const VK_K_KEY: Self = Self(0x025);
    pub const VK_L_KEY: Self = Self(0x026);
    pub const VK_OEM_1: Self = Self(0x027);
    pub const VK_OEM_7: Self = Self(0x028);
    pub const VK_OEM_3: Self = Self(0x029);
    pub const VK_SHIFT_L: Self = Self(0x02A);
    pub const VK_OEM_5: Self = Self(0x02B);
    pub const VK_Z_KEY: Self = Self(0x02C);
    pub const VK_X_KEY: Self = Self(0x02D);
    pub const VK_C_KEY: Self = Self(0x02E);
    pub const VK_V_KEY: Self = Self(0x02F);
    pub const VK_B_KEY: Self = Self(0x030);
    pub const VK_N_KEY: Self = Self(0x031);
    pub const VK_M_KEY: Self = Self(0x032);
    pub const VK_OEM_COMMA: Self = Self(0x33);
    pub const VK_OEM_PERIOD: Self = Self(0x34);
    pub const VK_OEM_2: Self = Self(0x035);
    pub const VK_SHIFT_R: Self = Self(0x036);
    pub const VK_MULTIPLY: Self = Self(0x037);
    pub const VK_ALT_L: Self = Self(0x038);
    pub const VK_SPACE: Self = Self(0x039);
    pub const VK_CAPITAL: Self = Self(0x03A);
    pub const VK_F1: Self = Self(0x03B);
    pub const VK_F2: Self = Self(0x03C);
    pub const VK_F3: Self = Self(0x03D);
    pub const VK_F4: Self = Self(0x03E);
    pub const VK_F5: Self = Self(0x03F);
    pub const VK_F6: Self = Self(0x040);
    pub const VK_F7: Self = Self(0x041);
    pub const VK_F8: Self = Self(0x042);
    pub const VK_F9: Self = Self(0x043);
    pub const VK_F10: Self = Self(0x044);
    pub const VK_F11: Self = Self(0x057);
    pub const VK_F12: Self = Self(0x058);
    pub const VK_NUM_LOCK: Self = Self(0x045);
    pub const VK_SCROLL: Self = Self(0x046);
    pub const VK_BREAK: Self = Self(0x100);
    pub const VK_KEYPAD_ENTER: Self = Self(0x11C);
    pub const VK_CONTROL_R: Self = Self(0x11D);
    pub const VK_DIVIDE: Self = Self(0x135);
    pub const VK_SNAPSHOT: Self = Self(0x137);
    pub const VK_ALT_R: Self = Self(0x138);
    pub const VK_HOME: Self = Self(0x147);
    pub const VK_UP: Self = Self(0x148);
    pub const PAGE_UP: Self = Self(0x149);
    pub const VK_LEFT: Self = Self(0x14B);
    pub const VK_RIGHT: Self = Self(0x14D);
    pub const VK_END: Self = Self(0x14F);
    pub const VK_DOWN: Self = Self(0x150);
    pub const PAGE_DOWN: Self = Self(0x151);
    pub const VK_INSERT: Self = Self(0x152);
    pub const VK_DELETE: Self = Self(0x153);
    // VMRC doesn't separate left and right super keys, so they share the same code.
    pub const VK_WIN_L: Self = Self(0x15B);
    pub const VK_WIN_R: Self = Self(0x15B);
    pub const VK_MENU: Self = Self(0x15D);
    pub const VK_SYS_REQ: Self = Self(0x054);
    pub const VK_OEM_102: Self = Self(0x056);
    pub const VK_NUMPAD1: Self = Self(0x04F);
    pub const VK_NUMPAD2: Self = Self(0x050);
    pub const VK_NUMPAD3: Self = Self(0x051);
    pub const VK_NUMPAD4: Self = Self(0x04B);
    pub const VK_NUMPAD5: Self = Self(0x04C);
    pub const VK_NUMPAD6: Self = Self(0x04D);
    pub const VK_NUMPAD7: Self = Self(0x047);
    pub const VK_NUMPAD8: Self = Self(0x048);
    pub const VK_NUMPAD9: Self = Self(0x049);
    pub const VK_NUMPAD0: Self = Self(0x052);
    pub const VK_SUBTRACT: Self = Self(0x04A);
    pub const VK_ADD: Self = Self(0x04E);
    pub const VK_DEL: Self = Self(0x053);
}

impl VmrcKeyboard {
    // Matches Keysym to a VmrcKeyboard.
    //
    // NativeSession reference: https://github.com/Devolutions/NativeSessions/blob/b077184a79d2a5938bcc3004cdc4f4871ea028ff/Protocols/Vnc/Devolutions.Vnc.Windows/Vmrc/KeyMap.cs#L9-L113
    pub fn from_keysym(key: Keysym) -> Option<Self> {
        match key {
            Keysym::Escape => Some(Self::VK_ESCAPE),
            Keysym::_1 => Some(Self::VK_1_KEY),
            Keysym::_2 => Some(Self::VK_2_KEY),
            Keysym::_3 => Some(Self::VK_3_KEY),
            Keysym::_4 => Some(Self::VK_4_KEY),
            Keysym::_5 => Some(Self::VK_5_KEY),
            Keysym::_6 => Some(Self::VK_6_KEY),
            Keysym::_7 => Some(Self::VK_7_KEY),
            Keysym::_8 => Some(Self::VK_8_KEY),
            Keysym::_9 => Some(Self::VK_9_KEY),
            Keysym::_0 => Some(Self::VK_0_KEY),
            Keysym::minus => Some(Self::VK_OEM_MINUS),
            Keysym::equal => Some(Self::VK_OEM_PLUS),
            Keysym::BackSpace => Some(Self::VK_BACKSPACE),
            Keysym::Tab | Keysym::KP_Tab => Some(Self::VK_TAB),
            Keysym::Q | Keysym::q => Some(Self::VK_Q_KEY),
            Keysym::W | Keysym::w => Some(Self::VK_W_KEY),
            Keysym::E | Keysym::e => Some(Self::VK_E_KEY),
            Keysym::R | Keysym::r => Some(Self::VK_R_KEY),
            Keysym::T | Keysym::t => Some(Self::VK_T_KEY),
            Keysym::Y | Keysym::y => Some(Self::VK_Y_KEY),
            Keysym::U | Keysym::u => Some(Self::VK_U_KEY),
            Keysym::I | Keysym::i => Some(Self::VK_I_KEY),
            Keysym::O | Keysym::o => Some(Self::VK_O_KEY),
            Keysym::P | Keysym::p => Some(Self::VK_P_KEY),
            Keysym::bracketleft => Some(Self::VK_OEM_4),
            Keysym::bracketright => Some(Self::VK_OEM_6),
            Keysym::Return | Keysym::KP_Enter => Some(Self::VK_ENTER),
            Keysym::Control_L => Some(Self::VK_CONTROL_L),
            Keysym::A | Keysym::a => Some(Self::VK_A_KEY),
            Keysym::S | Keysym::s => Some(Self::VK_S_KEY),
            Keysym::D | Keysym::d => Some(Self::VK_D_KEY),
            Keysym::F | Keysym::f => Some(Self::VK_F_KEY),
            Keysym::G | Keysym::g => Some(Self::VK_G_KEY),
            Keysym::H | Keysym::h => Some(Self::VK_H_KEY),
            Keysym::J | Keysym::j => Some(Self::VK_J_KEY),
            Keysym::K | Keysym::k => Some(Self::VK_K_KEY),
            Keysym::L | Keysym::l => Some(Self::VK_L_KEY),
            Keysym::semicolon => Some(Self::VK_OEM_1),
            Keysym::apostrophe => Some(Self::VK_OEM_7),
            Keysym::grave => Some(Self::VK_OEM_3),
            Keysym::Shift_L => Some(Self::VK_SHIFT_L),
            Keysym::backslash | Keysym::KP_Divide => Some(Self::VK_OEM_5),
            Keysym::Z | Keysym::z => Some(Self::VK_Z_KEY),
            Keysym::X | Keysym::x => Some(Self::VK_X_KEY),
            Keysym::C | Keysym::c => Some(Self::VK_C_KEY),
            Keysym::V | Keysym::v => Some(Self::VK_V_KEY),
            Keysym::B | Keysym::b => Some(Self::VK_B_KEY),
            Keysym::N | Keysym::n => Some(Self::VK_N_KEY),
            Keysym::M | Keysym::m => Some(Self::VK_M_KEY),
            Keysym::comma | Keysym::KP_Separator => Some(Self::VK_OEM_COMMA),
            Keysym::period | Keysym::KP_Decimal => Some(Self::VK_OEM_PERIOD),
            Keysym::slash => Some(Self::VK_OEM_2),
            Keysym::Shift_R => Some(Self::VK_SHIFT_R),
            Keysym::asterisk | Keysym::KP_Multiply => Some(Self::VK_MULTIPLY),
            Keysym::Alt_L => Some(Self::VK_ALT_L),
            Keysym::space | Keysym::KP_Space => Some(Self::VK_SPACE),
            Keysym::Caps_Lock => Some(Self::VK_CAPITAL),
            Keysym::F1 | Keysym::KP_F1 => Some(Self::VK_F1),
            Keysym::F2 | Keysym::KP_F2 => Some(Self::VK_F2),
            Keysym::F3 | Keysym::KP_F3 => Some(Self::VK_F3),
            Keysym::F4 | Keysym::KP_F4 => Some(Self::VK_F4),
            Keysym::F5 => Some(Self::VK_F5),
            Keysym::F6 => Some(Self::VK_F6),
            Keysym::F7 => Some(Self::VK_F7),
            Keysym::F8 => Some(Self::VK_F8),
            Keysym::F9 => Some(Self::VK_F9),
            Keysym::F10 => Some(Self::VK_F10),
            Keysym::F11 => Some(Self::VK_F11),
            Keysym::F12 => Some(Self::VK_F12),
            Keysym::Num_Lock => Some(Self::VK_NUM_LOCK),
            Keysym::Scroll_Lock => Some(Self::VK_SCROLL),
            Keysym::Control_R => Some(Self::VK_CONTROL_R),
            Keysym::Alt_R => Some(Self::VK_ALT_R),
            Keysym::Home | Keysym::KP_Home => Some(Self::VK_HOME),
            Keysym::Up | Keysym::KP_Up => Some(Self::VK_UP),
            Keysym::Page_Up | Keysym::KP_Page_Up => Some(Self::PAGE_UP),
            Keysym::Left | Keysym::KP_Left => Some(Self::VK_LEFT),
            Keysym::Right | Keysym::KP_Right => Some(Self::VK_RIGHT),
            Keysym::End | Keysym::KP_End => Some(Self::VK_END),
            Keysym::Down | Keysym::KP_Down => Some(Self::VK_DOWN),
            Keysym::Page_Down | Keysym::KP_Page_Down => Some(Self::PAGE_DOWN),
            Keysym::Insert | Keysym::KP_Insert => Some(Self::VK_INSERT),
            Keysym::Delete | Keysym::KP_Delete => Some(Self::VK_DELETE),
            Keysym::Pause => Some(Self::VK_BREAK),
            Keysym::Super_R => Some(Self::VK_WIN_R),
            Keysym::Super_L => Some(Self::VK_WIN_L),
            Keysym::KP_0 => Some(Self::VK_NUMPAD0),
            Keysym::KP_1 => Some(Self::VK_NUMPAD1),
            Keysym::KP_2 => Some(Self::VK_NUMPAD2),
            Keysym::KP_3 => Some(Self::VK_NUMPAD3),
            Keysym::KP_4 => Some(Self::VK_NUMPAD4),
            Keysym::KP_5 => Some(Self::VK_NUMPAD5),
            Keysym::KP_6 => Some(Self::VK_NUMPAD6),
            Keysym::KP_7 => Some(Self::VK_NUMPAD7),
            Keysym::KP_8 => Some(Self::VK_NUMPAD8),
            Keysym::KP_9 => Some(Self::VK_NUMPAD9),
            Keysym::KP_Add => Some(Self::VK_ADD),
            Keysym::KP_Subtract => Some(Self::VK_SUBTRACT),
            _ => None,
        }
    }
}

impl From<VmrcKeyboard> for u32 {
    fn from(value: VmrcKeyboard) -> Self {
        value.0
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct VmrcMouseButtonMask: u8 {
        const LEFT = 0b0000_0001;
        const RIGHT = 0b0000_0010;
        const MIDDLE = 0b0000_0100;
        const X1 = 0b0000_1000;
        const X2 = 0b0001_0000;

        const _ = !0;
    }
}

impl VmrcMouseButtonMask {
    pub(crate) fn from_mouse_button(value: MouseButton) -> Self {
        match value {
            MouseButton::Left => Self::LEFT,
            MouseButton::Middle => Self::MIDDLE,
            MouseButton::Right => Self::RIGHT,
            MouseButton::X1 => Self::X1,
            MouseButton::X2 => Self::X2,
        }
    }
}
