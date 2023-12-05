use core::fmt::Display;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct KeySym(u32);

impl KeySym {
    pub const fn as_u32(self) -> u32 {
        self.0
    }

    pub const fn from_u32(keysym: u32) -> Self {
        Self(keysym)
    }
}

impl Display for KeySym {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{:#06x}", self.0)
    }
}

/// Constants found in X11/keysymdef.h
///
/// NOTE: the open parenthesis `(` before the Unicode value `U+XXXX` means that the keysym has the
/// same Unicode mapping as another one. It represents a case where keysyms distinguish between
/// several characters that Unicode has unified into a single one.
#[allow(non_upper_case_globals)]
impl KeySym {
    /// Void symbol
    pub const XK_VoidSymbol: KeySym = KeySym(0xffffff);

    // == XK_MISCELLANY == //

    // TTY function keys, cleverly chosen to map to ASCII

    /// Back space, back char
    pub const XK_BackSpace: KeySym = KeySym(0xff08);
    pub const XK_Tab: KeySym = KeySym(0xff09);
    /// Linefeed, LF
    pub const XK_Linefeed: KeySym = KeySym(0xff0a);
    pub const XK_Clear: KeySym = KeySym(0xff0b);
    /// Return, enter
    pub const XK_Return: KeySym = KeySym(0xff0d);
    /// Pause, hold
    pub const XK_Pause: KeySym = KeySym(0xff13);
    pub const XK_Scroll_Lock: KeySym = KeySym(0xff14);
    pub const XK_Sys_Req: KeySym = KeySym(0xff15);
    pub const XK_Escape: KeySym = KeySym(0xff1b);
    /// Delete, rubout
    pub const XK_Delete: KeySym = KeySym(0xffff);

    // International & multi-key character composition

    /// Multi-key character compose
    pub const XK_Multi_key: KeySym = KeySym(0xff20);
    pub const XK_Codeinput: KeySym = KeySym(0xff37);
    pub const XK_SingleCandidate: KeySym = KeySym(0xff3c);
    pub const XK_MultipleCandidate: KeySym = KeySym(0xff3d);
    pub const XK_PreviousCandidate: KeySym = KeySym(0xff3e);

    // Japanese keyboard support

    /// Kanji, Kanji convert
    pub const XK_Kanji: KeySym = KeySym(0xff21);
    /// Cancel Conversion
    pub const XK_Muhenkan: KeySym = KeySym(0xff22);
    /// Start/Stop Conversion
    pub const XK_Henkan_Mode: KeySym = KeySym(0xff23);
    /// to Romaji
    pub const XK_Romaji: KeySym = KeySym(0xff24);
    /// to Hiragana
    pub const XK_Hiragana: KeySym = KeySym(0xff25);
    /// to Katakana
    pub const XK_Katakana: KeySym = KeySym(0xff26);
    /// Hiragana/Katakana toggle
    pub const XK_Hiragana_Katakana: KeySym = KeySym(0xff27);
    /// to Zenkaku
    pub const XK_Zenkaku: KeySym = KeySym(0xff28);
    /// to Hankaku
    pub const XK_Hankaku: KeySym = KeySym(0xff29);
    /// Zenkaku/Hankaku toggle
    pub const XK_Zenkaku_Hankaku: KeySym = KeySym(0xff2a);
    /// Add to Dictionary
    pub const XK_Touroku: KeySym = KeySym(0xff2b);
    /// Delete from Dictionary
    pub const XK_Massyo: KeySym = KeySym(0xff2c);
    /// Kana Lock
    pub const XK_Kana_Lock: KeySym = KeySym(0xff2d);
    /// Kana Shift
    pub const XK_Kana_Shift: KeySym = KeySym(0xff2e);
    /// Alphanumeric Shift
    pub const XK_Eisu_Shift: KeySym = KeySym(0xff2f);
    /// Alphanumeric toggle
    pub const XK_Eisu_toggle: KeySym = KeySym(0xff30);
    /// Codeinput
    pub const XK_Kanji_Bangou: KeySym = KeySym(0xff37);
    /// Multiple/All Candidate(s)
    pub const XK_Zen_Koho: KeySym = KeySym(0xff3d);
    /// Previous Candidate
    pub const XK_Mae_Koho: KeySym = KeySym(0xff3e);

    // Cursor control & motion

    pub const XK_Home: KeySym = KeySym(0xff50);
    /// Move left, left arrow
    pub const XK_Left: KeySym = KeySym(0xff51);
    /// Move up, up arrow
    pub const XK_Up: KeySym = KeySym(0xff52);
    /// Move right, right arrow
    pub const XK_Right: KeySym = KeySym(0xff53);
    /// Move down, down arrow
    pub const XK_Down: KeySym = KeySym(0xff54);
    /// Prior, previous
    pub const XK_Prior: KeySym = KeySym(0xff55);
    pub const XK_Page_Up: KeySym = KeySym(0xff55);
    /// Next
    pub const XK_Next: KeySym = KeySym(0xff56);
    pub const XK_Page_Down: KeySym = KeySym(0xff56);
    /// EOL
    pub const XK_End: KeySym = KeySym(0xff57);
    /// BOL
    pub const XK_Begin: KeySym = KeySym(0xff58);

    // Special Windows keyboard keys

    pub const XK_Win_L: KeySym = KeySym(0xFF5B);
    pub const XK_Win_R: KeySym = KeySym(0xFF5C);
    pub const XK_App: KeySym = KeySym(0xFF5D);

    // Misc Functions

    /// Select, mark
    pub const XK_Select: KeySym = KeySym(0xff60);
    pub const XK_Print: KeySym = KeySym(0xff61);
    /// Execute, run, do
    pub const XK_Execute: KeySym = KeySym(0xff62);
    /// Insert, insert here
    pub const XK_Insert: KeySym = KeySym(0xff63);
    pub const XK_Undo: KeySym = KeySym(0xff65);
    /// Redo, again
    pub const XK_Redo: KeySym = KeySym(0xff66);
    pub const XK_Menu: KeySym = KeySym(0xff67);
    /// Find, search
    pub const XK_Find: KeySym = KeySym(0xff68);
    /// Cancel, stop, abort, exit
    pub const XK_Cancel: KeySym = KeySym(0xff69);
    /// Help
    pub const XK_Help: KeySym = KeySym(0xff6a);
    pub const XK_Break: KeySym = KeySym(0xff6b);
    /// Character set switch
    pub const XK_Mode_switch: KeySym = KeySym(0xff7e);
    pub const XK_Num_Lock: KeySym = KeySym(0xff7f);

    // Keypad Functions, keypad numbers cleverly chosen to map to ascii

    /// Space
    pub const XK_KP_Space: KeySym = KeySym(0xff80);
    pub const XK_KP_Tab: KeySym = KeySym(0xff89);
    /// Enter
    pub const XK_KP_Enter: KeySym = KeySym(0xff8d);
    /// PF1, KP_A, ...
    pub const XK_KP_F1: KeySym = KeySym(0xff91);
    pub const XK_KP_F2: KeySym = KeySym(0xff92);
    pub const XK_KP_F3: KeySym = KeySym(0xff93);
    pub const XK_KP_F4: KeySym = KeySym(0xff94);
    pub const XK_KP_Home: KeySym = KeySym(0xff95);
    pub const XK_KP_Left: KeySym = KeySym(0xff96);
    pub const XK_KP_Up: KeySym = KeySym(0xff97);
    pub const XK_KP_Right: KeySym = KeySym(0xff98);
    pub const XK_KP_Down: KeySym = KeySym(0xff99);
    pub const XK_KP_Prior: KeySym = KeySym(0xff9a);
    pub const XK_KP_Page_Up: KeySym = KeySym(0xff9a);
    pub const XK_KP_Next: KeySym = KeySym(0xff9b);
    pub const XK_KP_Page_Down: KeySym = KeySym(0xff9b);
    pub const XK_KP_End: KeySym = KeySym(0xff9c);
    pub const XK_KP_Begin: KeySym = KeySym(0xff9d);
    pub const XK_KP_Insert: KeySym = KeySym(0xff9e);
    pub const XK_KP_Delete: KeySym = KeySym(0xff9f);
    /// Equals
    pub const XK_KP_Equal: KeySym = KeySym(0xffbd);
    pub const XK_KP_Multiply: KeySym = KeySym(0xffaa);
    pub const XK_KP_Add: KeySym = KeySym(0xffab);
    /// Separator, often comma
    pub const XK_KP_Separator: KeySym = KeySym(0xffac);
    pub const XK_KP_Subtract: KeySym = KeySym(0xffad);
    pub const XK_KP_Decimal: KeySym = KeySym(0xffae);
    pub const XK_KP_Divide: KeySym = KeySym(0xffaf);

    pub const XK_KP_0: KeySym = KeySym(0xffb0);
    pub const XK_KP_1: KeySym = KeySym(0xffb1);
    pub const XK_KP_2: KeySym = KeySym(0xffb2);
    pub const XK_KP_3: KeySym = KeySym(0xffb3);
    pub const XK_KP_4: KeySym = KeySym(0xffb4);
    pub const XK_KP_5: KeySym = KeySym(0xffb5);
    pub const XK_KP_6: KeySym = KeySym(0xffb6);
    pub const XK_KP_7: KeySym = KeySym(0xffb7);
    pub const XK_KP_8: KeySym = KeySym(0xffb8);
    pub const XK_KP_9: KeySym = KeySym(0xffb9);

    // == Auxiliary functions == //

    pub const XK_F1: KeySym = KeySym(0xffbe);
    pub const XK_F2: KeySym = KeySym(0xffbf);
    pub const XK_F3: KeySym = KeySym(0xffc0);
    pub const XK_F4: KeySym = KeySym(0xffc1);
    pub const XK_F5: KeySym = KeySym(0xffc2);
    pub const XK_F6: KeySym = KeySym(0xffc3);
    pub const XK_F7: KeySym = KeySym(0xffc4);
    pub const XK_F8: KeySym = KeySym(0xffc5);
    pub const XK_F9: KeySym = KeySym(0xffc6);
    pub const XK_F10: KeySym = KeySym(0xffc7);
    pub const XK_F11: KeySym = KeySym(0xffc8);
    pub const XK_L1: KeySym = KeySym(0xffc8);
    pub const XK_F12: KeySym = KeySym(0xffc9);
    pub const XK_L2: KeySym = KeySym(0xffc9);
    pub const XK_F13: KeySym = KeySym(0xffca);
    pub const XK_L3: KeySym = KeySym(0xffca);
    pub const XK_F14: KeySym = KeySym(0xffcb);
    pub const XK_L4: KeySym = KeySym(0xffcb);
    pub const XK_F15: KeySym = KeySym(0xffcc);
    pub const XK_L5: KeySym = KeySym(0xffcc);
    pub const XK_F16: KeySym = KeySym(0xffcd);
    pub const XK_L6: KeySym = KeySym(0xffcd);
    pub const XK_F17: KeySym = KeySym(0xffce);
    pub const XK_L7: KeySym = KeySym(0xffce);
    pub const XK_F18: KeySym = KeySym(0xffcf);
    pub const XK_L8: KeySym = KeySym(0xffcf);
    pub const XK_F19: KeySym = KeySym(0xffd0);
    pub const XK_L9: KeySym = KeySym(0xffd0);
    pub const XK_F20: KeySym = KeySym(0xffd1);
    pub const XK_L10: KeySym = KeySym(0xffd1);
    pub const XK_F21: KeySym = KeySym(0xffd2);
    pub const XK_R1: KeySym = KeySym(0xffd2);
    pub const XK_F22: KeySym = KeySym(0xffd3);
    pub const XK_R2: KeySym = KeySym(0xffd3);
    pub const XK_F23: KeySym = KeySym(0xffd4);
    pub const XK_R3: KeySym = KeySym(0xffd4);
    pub const XK_F24: KeySym = KeySym(0xffd5);
    pub const XK_R4: KeySym = KeySym(0xffd5);
    pub const XK_F25: KeySym = KeySym(0xffd6);
    pub const XK_R5: KeySym = KeySym(0xffd6);
    pub const XK_F26: KeySym = KeySym(0xffd7);
    pub const XK_R6: KeySym = KeySym(0xffd7);
    pub const XK_F27: KeySym = KeySym(0xffd8);
    pub const XK_R7: KeySym = KeySym(0xffd8);
    pub const XK_F28: KeySym = KeySym(0xffd9);
    pub const XK_R8: KeySym = KeySym(0xffd9);
    pub const XK_F29: KeySym = KeySym(0xffda);
    pub const XK_R9: KeySym = KeySym(0xffda);
    pub const XK_F30: KeySym = KeySym(0xffdb);
    pub const XK_R10: KeySym = KeySym(0xffdb);
    pub const XK_F31: KeySym = KeySym(0xffdc);
    pub const XK_R11: KeySym = KeySym(0xffdc);
    pub const XK_F32: KeySym = KeySym(0xffdd);
    pub const XK_R12: KeySym = KeySym(0xffdd);
    pub const XK_F33: KeySym = KeySym(0xffde);
    pub const XK_R13: KeySym = KeySym(0xffde);
    pub const XK_F34: KeySym = KeySym(0xffdf);
    pub const XK_R14: KeySym = KeySym(0xffdf);
    pub const XK_F35: KeySym = KeySym(0xffe0);
    pub const XK_R15: KeySym = KeySym(0xffe0);

    // Modifiers

    /// Left shift
    pub const XK_Shift_L: KeySym = KeySym(0xffe1);
    /// Right shift
    pub const XK_Shift_R: KeySym = KeySym(0xffe2);
    /// Left control
    pub const XK_Control_L: KeySym = KeySym(0xffe3);
    /// Right control
    pub const XK_Control_R: KeySym = KeySym(0xffe4);
    /// Caps lock
    pub const XK_Caps_Lock: KeySym = KeySym(0xffe5);
    /// Shift lock
    pub const XK_Shift_Lock: KeySym = KeySym(0xffe6);
    /// Left meta
    pub const XK_Meta_L: KeySym = KeySym(0xffe7);
    /// Right meta
    pub const XK_Meta_R: KeySym = KeySym(0xffe8);
    /// Left alt
    pub const XK_Alt_L: KeySym = KeySym(0xffe9);
    /// Right alt
    pub const XK_Alt_R: KeySym = KeySym(0xffea);
    /// Left super
    pub const XK_Super_L: KeySym = KeySym(0xffeb);
    /// Right super
    pub const XK_Super_R: KeySym = KeySym(0xffec);
    /// Left hyper
    pub const XK_Hyper_L: KeySym = KeySym(0xffed);
    /// Right hyper
    pub const XK_Hyper_R: KeySym = KeySym(0xffee);

    // == 3270 terminal keys == //
    pub const XK_3270_EraseEOF: KeySym = KeySym(0xfd06);
    pub const XK_3270_Attn: KeySym = KeySym(0xfd0e);
    pub const XK_3270_Play: KeySym = KeySym(0xfd16);
    pub const XK_3270_ExSelect: KeySym = KeySym(0xfd1b);
    pub const XK_3270_CursorSelect: KeySym = KeySym(0xfd1c);
    pub const XK_3270_PrintScreen: KeySym = KeySym(0xfd1d);
    pub const XK_3270_Enter: KeySym = KeySym(0xfd1e);

    // == Latin 1 (ISO/IEC 8859-1 = Unicode U+0020..U+00FF) == //

    /// U+0020 SPACE
    pub const XK_space: KeySym = KeySym(0x0020);
    /// U+0021 EXCLAMATION MARK
    pub const XK_exclam: KeySym = KeySym(0x0021);
    /// U+0022 QUOTATION MARK
    pub const XK_quotedbl: KeySym = KeySym(0x0022);
    /// U+0023 NUMBER SIGN
    pub const XK_numbersign: KeySym = KeySym(0x0023);
    /// U+0024 DOLLAR SIGN
    pub const XK_dollar: KeySym = KeySym(0x0024);
    /// U+0025 PERCENT SIGN
    pub const XK_percent: KeySym = KeySym(0x0025);
    /// U+0026 AMPERSAND
    pub const XK_ampersand: KeySym = KeySym(0x0026);
    /// U+0027 APOSTROPHE
    pub const XK_apostrophe: KeySym = KeySym(0x0027);
    /// U+0028 LEFT PARENTHESIS
    pub const XK_parenleft: KeySym = KeySym(0x0028);
    /// U+0029 RIGHT PARENTHESIS
    pub const XK_parenright: KeySym = KeySym(0x0029);
    /// U+002A ASTERISK
    pub const XK_asterisk: KeySym = KeySym(0x002a);
    /// U+002B PLUS SIGN
    pub const XK_plus: KeySym = KeySym(0x002b);
    /// U+002C COMMA
    pub const XK_comma: KeySym = KeySym(0x002c);
    /// U+002D HYPHEN-MINUS
    pub const XK_minus: KeySym = KeySym(0x002d);
    /// U+002E FULL STOP
    pub const XK_period: KeySym = KeySym(0x002e);
    /// U+002F SOLIDUS
    pub const XK_slash: KeySym = KeySym(0x002f);
    /// U+0030 DIGIT ZERO
    pub const XK_0: KeySym = KeySym(0x0030);
    /// U+0031 DIGIT ONE
    pub const XK_1: KeySym = KeySym(0x0031);
    /// U+0032 DIGIT TWO
    pub const XK_2: KeySym = KeySym(0x0032);
    /// U+0033 DIGIT THREE
    pub const XK_3: KeySym = KeySym(0x0033);
    /// U+0034 DIGIT FOUR
    pub const XK_4: KeySym = KeySym(0x0034);
    /// U+0035 DIGIT FIVE
    pub const XK_5: KeySym = KeySym(0x0035);
    /// U+0036 DIGIT SIX
    pub const XK_6: KeySym = KeySym(0x0036);
    /// U+0037 DIGIT SEVEN
    pub const XK_7: KeySym = KeySym(0x0037);
    /// U+0038 DIGIT EIGHT
    pub const XK_8: KeySym = KeySym(0x0038);
    /// U+0039 DIGIT NINE
    pub const XK_9: KeySym = KeySym(0x0039);
    /// U+003A COLON
    pub const XK_colon: KeySym = KeySym(0x003a);
    /// U+003B SEMICOLON
    pub const XK_semicolon: KeySym = KeySym(0x003b);
    /// U+003C LESS-THAN SIGN
    pub const XK_less: KeySym = KeySym(0x003c);
    /// U+003D EQUALS SIGN
    pub const XK_equal: KeySym = KeySym(0x003d);
    /// U+003E GREATER-THAN SIGN
    pub const XK_greater: KeySym = KeySym(0x003e);
    /// U+003F QUESTION MARK
    pub const XK_question: KeySym = KeySym(0x003f);
    /// U+0040 COMMERCIAL AT
    pub const XK_at: KeySym = KeySym(0x0040);
    /// U+0041 LATIN CAPITAL LETTER A
    pub const XK_A: KeySym = KeySym(0x0041);
    /// U+0042 LATIN CAPITAL LETTER B
    pub const XK_B: KeySym = KeySym(0x0042);
    /// U+0043 LATIN CAPITAL LETTER C
    pub const XK_C: KeySym = KeySym(0x0043);
    /// U+0044 LATIN CAPITAL LETTER D
    pub const XK_D: KeySym = KeySym(0x0044);
    /// U+0045 LATIN CAPITAL LETTER E
    pub const XK_E: KeySym = KeySym(0x0045);
    /// U+0046 LATIN CAPITAL LETTER F
    pub const XK_F: KeySym = KeySym(0x0046);
    /// U+0047 LATIN CAPITAL LETTER G
    pub const XK_G: KeySym = KeySym(0x0047);
    /// U+0048 LATIN CAPITAL LETTER H
    pub const XK_H: KeySym = KeySym(0x0048);
    /// U+0049 LATIN CAPITAL LETTER I
    pub const XK_I: KeySym = KeySym(0x0049);
    /// U+004A LATIN CAPITAL LETTER J
    pub const XK_J: KeySym = KeySym(0x004a);
    /// U+004B LATIN CAPITAL LETTER K
    pub const XK_K: KeySym = KeySym(0x004b);
    /// U+004C LATIN CAPITAL LETTER L
    pub const XK_L: KeySym = KeySym(0x004c);
    /// U+004D LATIN CAPITAL LETTER M
    pub const XK_M: KeySym = KeySym(0x004d);
    /// U+004E LATIN CAPITAL LETTER N
    pub const XK_N: KeySym = KeySym(0x004e);
    /// U+004F LATIN CAPITAL LETTER O
    pub const XK_O: KeySym = KeySym(0x004f);
    /// U+0050 LATIN CAPITAL LETTER P
    pub const XK_P: KeySym = KeySym(0x0050);
    /// U+0051 LATIN CAPITAL LETTER Q
    pub const XK_Q: KeySym = KeySym(0x0051);
    /// U+0052 LATIN CAPITAL LETTER R
    pub const XK_R: KeySym = KeySym(0x0052);
    /// U+0053 LATIN CAPITAL LETTER S
    pub const XK_S: KeySym = KeySym(0x0053);
    /// U+0054 LATIN CAPITAL LETTER T
    pub const XK_T: KeySym = KeySym(0x0054);
    /// U+0055 LATIN CAPITAL LETTER U
    pub const XK_U: KeySym = KeySym(0x0055);
    /// U+0056 LATIN CAPITAL LETTER V
    pub const XK_V: KeySym = KeySym(0x0056);
    /// U+0057 LATIN CAPITAL LETTER W
    pub const XK_W: KeySym = KeySym(0x0057);
    /// U+0058 LATIN CAPITAL LETTER X
    pub const XK_X: KeySym = KeySym(0x0058);
    /// U+0059 LATIN CAPITAL LETTER Y
    pub const XK_Y: KeySym = KeySym(0x0059);
    /// U+005A LATIN CAPITAL LETTER Z
    pub const XK_Z: KeySym = KeySym(0x005a);
    /// U+005B LEFT SQUARE BRACKET
    pub const XK_bracketleft: KeySym = KeySym(0x005b);
    /// U+005C REVERSE SOLIDUS
    pub const XK_backslash: KeySym = KeySym(0x005c);
    /// U+005D RIGHT SQUARE BRACKET
    pub const XK_bracketright: KeySym = KeySym(0x005d);
    /// U+005E CIRCUMFLEX ACCENT
    pub const XK_asciicircum: KeySym = KeySym(0x005e);
    /// U+005F LOW LINE
    pub const XK_underscore: KeySym = KeySym(0x005f);
    /// U+0060 GRAVE ACCENT
    pub const XK_grave: KeySym = KeySym(0x0060);
    /// U+0061 LATIN SMALL LETTER A
    pub const XK_a: KeySym = KeySym(0x0061);
    /// U+0062 LATIN SMALL LETTER B
    pub const XK_b: KeySym = KeySym(0x0062);
    /// U+0063 LATIN SMALL LETTER C
    pub const XK_c: KeySym = KeySym(0x0063);
    /// U+0064 LATIN SMALL LETTER D
    pub const XK_d: KeySym = KeySym(0x0064);
    /// U+0065 LATIN SMALL LETTER E
    pub const XK_e: KeySym = KeySym(0x0065);
    /// U+0066 LATIN SMALL LETTER F
    pub const XK_f: KeySym = KeySym(0x0066);
    /// U+0067 LATIN SMALL LETTER G
    pub const XK_g: KeySym = KeySym(0x0067);
    /// U+0068 LATIN SMALL LETTER H
    pub const XK_h: KeySym = KeySym(0x0068);
    /// U+0069 LATIN SMALL LETTER I
    pub const XK_i: KeySym = KeySym(0x0069);
    /// U+006A LATIN SMALL LETTER J
    pub const XK_j: KeySym = KeySym(0x006a);
    /// U+006B LATIN SMALL LETTER K
    pub const XK_k: KeySym = KeySym(0x006b);
    /// U+006C LATIN SMALL LETTER L
    pub const XK_l: KeySym = KeySym(0x006c);
    /// U+006D LATIN SMALL LETTER M
    pub const XK_m: KeySym = KeySym(0x006d);
    /// U+006E LATIN SMALL LETTER N
    pub const XK_n: KeySym = KeySym(0x006e);
    /// U+006F LATIN SMALL LETTER O
    pub const XK_o: KeySym = KeySym(0x006f);
    /// U+0070 LATIN SMALL LETTER P
    pub const XK_p: KeySym = KeySym(0x0070);
    /// U+0071 LATIN SMALL LETTER Q
    pub const XK_q: KeySym = KeySym(0x0071);
    /// U+0072 LATIN SMALL LETTER R
    pub const XK_r: KeySym = KeySym(0x0072);
    /// U+0073 LATIN SMALL LETTER S
    pub const XK_s: KeySym = KeySym(0x0073);
    /// U+0074 LATIN SMALL LETTER T
    pub const XK_t: KeySym = KeySym(0x0074);
    /// U+0075 LATIN SMALL LETTER U
    pub const XK_u: KeySym = KeySym(0x0075);
    /// U+0076 LATIN SMALL LETTER V
    pub const XK_v: KeySym = KeySym(0x0076);
    /// U+0077 LATIN SMALL LETTER W
    pub const XK_w: KeySym = KeySym(0x0077);
    /// U+0078 LATIN SMALL LETTER X
    pub const XK_x: KeySym = KeySym(0x0078);
    /// U+0079 LATIN SMALL LETTER Y
    pub const XK_y: KeySym = KeySym(0x0079);
    /// U+007A LATIN SMALL LETTER Z
    pub const XK_z: KeySym = KeySym(0x007a);
    /// U+007B LEFT CURLY BRACKET
    pub const XK_braceleft: KeySym = KeySym(0x007b);
    /// U+007C VERTICAL LINE
    pub const XK_bar: KeySym = KeySym(0x007c);
    /// U+007D RIGHT CURLY BRACKET
    pub const XK_braceright: KeySym = KeySym(0x007d);
    /// U+007E TILDE
    pub const XK_asciitilde: KeySym = KeySym(0x007e);

    /// U+00A0 NO-BREAK SPACE
    pub const XK_nobreakspace: KeySym = KeySym(0x00a0);
    /// U+00A1 INVERTED EXCLAMATION MARK
    pub const XK_exclamdown: KeySym = KeySym(0x00a1);
    /// U+00A2 CENT SIGN
    pub const XK_cent: KeySym = KeySym(0x00a2);
    /// U+00A3 POUND SIGN
    pub const XK_sterling: KeySym = KeySym(0x00a3);
    /// U+00A4 CURRENCY SIGN
    pub const XK_currency: KeySym = KeySym(0x00a4);
    /// U+00A5 YEN SIGN
    pub const XK_yen: KeySym = KeySym(0x00a5);
    /// U+00A6 BROKEN BAR
    pub const XK_brokenbar: KeySym = KeySym(0x00a6);
    /// U+00A7 SECTION SIGN
    pub const XK_section: KeySym = KeySym(0x00a7);
    /// U+00A8 DIAERESIS
    pub const XK_diaeresis: KeySym = KeySym(0x00a8);
    /// U+00A9 COPYRIGHT SIGN
    pub const XK_copyright: KeySym = KeySym(0x00a9);
    /// U+00AA FEMININE ORDINAL INDICATOR
    pub const XK_ordfeminine: KeySym = KeySym(0x00aa);
    /// U+00AB LEFT-POINTING DOUBLE ANGLE QUOTATION MARK
    pub const XK_guillemetleft: KeySym = KeySym(0x00ab);
    /// U+00AC NOT SIGN
    pub const XK_notsign: KeySym = KeySym(0x00ac);
    /// U+00AD SOFT HYPHEN
    pub const XK_hyphen: KeySym = KeySym(0x00ad);
    /// U+00AE REGISTERED SIGN
    pub const XK_registered: KeySym = KeySym(0x00ae);
    /// U+00AF MACRON
    pub const XK_macron: KeySym = KeySym(0x00af);
    /// U+00B0 DEGREE SIGN
    pub const XK_degree: KeySym = KeySym(0x00b0);
    /// U+00B1 PLUS-MINUS SIGN
    pub const XK_plusminus: KeySym = KeySym(0x00b1);
    /// U+00B2 SUPERSCRIPT TWO
    pub const XK_twosuperior: KeySym = KeySym(0x00b2);
    /// U+00B3 SUPERSCRIPT THREE
    pub const XK_threesuperior: KeySym = KeySym(0x00b3);
    /// U+00B4 ACUTE ACCENT
    pub const XK_acute: KeySym = KeySym(0x00b4);
    /// U+00B5 MICRO SIGN
    pub const XK_mu: KeySym = KeySym(0x00b5);
    /// U+00B6 PILCROW SIGN
    pub const XK_paragraph: KeySym = KeySym(0x00b6);
    /// U+00B7 MIDDLE DOT
    pub const XK_periodcentered: KeySym = KeySym(0x00b7);
    /// U+00B8 CEDILLA
    pub const XK_cedilla: KeySym = KeySym(0x00b8);
    /// U+00B9 SUPERSCRIPT ONE
    pub const XK_onesuperior: KeySym = KeySym(0x00b9);
    /// U+00BA MASCULINE ORDINAL INDICATOR
    pub const XK_ordmasculine: KeySym = KeySym(0x00ba);
    /// U+00BB RIGHT-POINTING DOUBLE ANGLE QUOTATION MARK
    pub const XK_guillemetright: KeySym = KeySym(0x00bb);
    /// U+00BC VULGAR FRACTION ONE QUARTER
    pub const XK_onequarter: KeySym = KeySym(0x00bc);
    /// U+00BD VULGAR FRACTION ONE HALF
    pub const XK_onehalf: KeySym = KeySym(0x00bd);
    /// U+00BE VULGAR FRACTION THREE QUARTERS
    pub const XK_threequarters: KeySym = KeySym(0x00be);
    /// U+00BF INVERTED QUESTION MARK
    pub const XK_questiondown: KeySym = KeySym(0x00bf);
    /// U+00C0 LATIN CAPITAL LETTER A WITH GRAVE
    pub const XK_Agrave: KeySym = KeySym(0x00c0);
    /// U+00C1 LATIN CAPITAL LETTER A WITH ACUTE
    pub const XK_Aacute: KeySym = KeySym(0x00c1);
    /// U+00C2 LATIN CAPITAL LETTER A WITH CIRCUMFLEX
    pub const XK_Acircumflex: KeySym = KeySym(0x00c2);
    /// U+00C3 LATIN CAPITAL LETTER A WITH TILDE
    pub const XK_Atilde: KeySym = KeySym(0x00c3);
    /// U+00C4 LATIN CAPITAL LETTER A WITH DIAERESIS
    pub const XK_Adiaeresis: KeySym = KeySym(0x00c4);
    /// U+00C5 LATIN CAPITAL LETTER A WITH RING ABOVE
    pub const XK_Aring: KeySym = KeySym(0x00c5);
    /// U+00C6 LATIN CAPITAL LETTER AE
    pub const XK_AE: KeySym = KeySym(0x00c6);
    /// U+00C7 LATIN CAPITAL LETTER C WITH CEDILLA
    pub const XK_Ccedilla: KeySym = KeySym(0x00c7);
    /// U+00C8 LATIN CAPITAL LETTER E WITH GRAVE
    pub const XK_Egrave: KeySym = KeySym(0x00c8);
    /// U+00C9 LATIN CAPITAL LETTER E WITH ACUTE
    pub const XK_Eacute: KeySym = KeySym(0x00c9);
    /// U+00CA LATIN CAPITAL LETTER E WITH CIRCUMFLEX
    pub const XK_Ecircumflex: KeySym = KeySym(0x00ca);
    /// U+00CB LATIN CAPITAL LETTER E WITH DIAERESIS
    pub const XK_Ediaeresis: KeySym = KeySym(0x00cb);
    /// U+00CC LATIN CAPITAL LETTER I WITH GRAVE
    pub const XK_Igrave: KeySym = KeySym(0x00cc);
    /// U+00CD LATIN CAPITAL LETTER I WITH ACUTE
    pub const XK_Iacute: KeySym = KeySym(0x00cd);
    /// U+00CE LATIN CAPITAL LETTER I WITH CIRCUMFLEX
    pub const XK_Icircumflex: KeySym = KeySym(0x00ce);
    /// U+00CF LATIN CAPITAL LETTER I WITH DIAERESIS
    pub const XK_Idiaeresis: KeySym = KeySym(0x00cf);
    /// U+00D0 LATIN CAPITAL LETTER ETH
    pub const XK_ETH: KeySym = KeySym(0x00d0);
    /// U+00D1 LATIN CAPITAL LETTER N WITH TILDE
    pub const XK_Ntilde: KeySym = KeySym(0x00d1);
    /// U+00D2 LATIN CAPITAL LETTER O WITH GRAVE
    pub const XK_Ograve: KeySym = KeySym(0x00d2);
    /// U+00D3 LATIN CAPITAL LETTER O WITH ACUTE
    pub const XK_Oacute: KeySym = KeySym(0x00d3);
    /// U+00D4 LATIN CAPITAL LETTER O WITH CIRCUMFLEX
    pub const XK_Ocircumflex: KeySym = KeySym(0x00d4);
    /// U+00D5 LATIN CAPITAL LETTER O WITH TILDE
    pub const XK_Otilde: KeySym = KeySym(0x00d5);
    /// U+00D6 LATIN CAPITAL LETTER O WITH DIAERESIS
    pub const XK_Odiaeresis: KeySym = KeySym(0x00d6);
    /// U+00D7 MULTIPLICATION SIGN
    pub const XK_multiply: KeySym = KeySym(0x00d7);
    /// U+00D8 LATIN CAPITAL LETTER O WITH STROKE
    pub const XK_Oslash: KeySym = KeySym(0x00d8);
    /// U+00D8 LATIN CAPITAL LETTER O WITH STROKE
    pub const XK_Ooblique: KeySym = KeySym(0x00d8);
    /// U+00D9 LATIN CAPITAL LETTER U WITH GRAVE
    pub const XK_Ugrave: KeySym = KeySym(0x00d9);
    /// U+00DA LATIN CAPITAL LETTER U WITH ACUTE
    pub const XK_Uacute: KeySym = KeySym(0x00da);
    /// U+00DB LATIN CAPITAL LETTER U WITH CIRCUMFLEX
    pub const XK_Ucircumflex: KeySym = KeySym(0x00db);
    /// U+00DC LATIN CAPITAL LETTER U WITH DIAERESIS
    pub const XK_Udiaeresis: KeySym = KeySym(0x00dc);
    /// U+00DD LATIN CAPITAL LETTER Y WITH ACUTE
    pub const XK_Yacute: KeySym = KeySym(0x00dd);
    /// U+00DE LATIN CAPITAL LETTER THORN
    pub const XK_THORN: KeySym = KeySym(0x00de);
    /// U+00DF LATIN SMALL LETTER SHARP S
    pub const XK_ssharp: KeySym = KeySym(0x00df);
    /// U+00E0 LATIN SMALL LETTER A WITH GRAVE
    pub const XK_agrave: KeySym = KeySym(0x00e0);
    /// U+00E1 LATIN SMALL LETTER A WITH ACUTE
    pub const XK_aacute: KeySym = KeySym(0x00e1);
    /// U+00E2 LATIN SMALL LETTER A WITH CIRCUMFLEX
    pub const XK_acircumflex: KeySym = KeySym(0x00e2);
    /// U+00E3 LATIN SMALL LETTER A WITH TILDE
    pub const XK_atilde: KeySym = KeySym(0x00e3);
    /// U+00E4 LATIN SMALL LETTER A WITH DIAERESIS
    pub const XK_adiaeresis: KeySym = KeySym(0x00e4);
    /// U+00E5 LATIN SMALL LETTER A WITH RING ABOVE
    pub const XK_aring: KeySym = KeySym(0x00e5);
    /// U+00E6 LATIN SMALL LETTER AE
    pub const XK_ae: KeySym = KeySym(0x00e6);
    /// U+00E7 LATIN SMALL LETTER C WITH CEDILLA
    pub const XK_ccedilla: KeySym = KeySym(0x00e7);
    /// U+00E8 LATIN SMALL LETTER E WITH GRAVE
    pub const XK_egrave: KeySym = KeySym(0x00e8);
    /// U+00E9 LATIN SMALL LETTER E WITH ACUTE
    pub const XK_eacute: KeySym = KeySym(0x00e9);
    /// U+00EA LATIN SMALL LETTER E WITH CIRCUMFLEX
    pub const XK_ecircumflex: KeySym = KeySym(0x00ea);
    /// U+00EB LATIN SMALL LETTER E WITH DIAERESIS
    pub const XK_ediaeresis: KeySym = KeySym(0x00eb);
    /// U+00EC LATIN SMALL LETTER I WITH GRAVE
    pub const XK_igrave: KeySym = KeySym(0x00ec);
    /// U+00ED LATIN SMALL LETTER I WITH ACUTE
    pub const XK_iacute: KeySym = KeySym(0x00ed);
    /// U+00EE LATIN SMALL LETTER I WITH CIRCUMFLEX
    pub const XK_icircumflex: KeySym = KeySym(0x00ee);
    /// U+00EF LATIN SMALL LETTER I WITH DIAERESIS
    pub const XK_idiaeresis: KeySym = KeySym(0x00ef);
    /// U+00F0 LATIN SMALL LETTER ETH
    pub const XK_eth: KeySym = KeySym(0x00f0);
    /// U+00F1 LATIN SMALL LETTER N WITH TILDE
    pub const XK_ntilde: KeySym = KeySym(0x00f1);
    /// U+00F2 LATIN SMALL LETTER O WITH GRAVE
    pub const XK_ograve: KeySym = KeySym(0x00f2);
    /// U+00F3 LATIN SMALL LETTER O WITH ACUTE
    pub const XK_oacute: KeySym = KeySym(0x00f3);
    /// U+00F4 LATIN SMALL LETTER O WITH CIRCUMFLEX
    pub const XK_ocircumflex: KeySym = KeySym(0x00f4);
    /// U+00F5 LATIN SMALL LETTER O WITH TILDE
    pub const XK_otilde: KeySym = KeySym(0x00f5);
    /// U+00F6 LATIN SMALL LETTER O WITH DIAERESIS
    pub const XK_odiaeresis: KeySym = KeySym(0x00f6);
    /// U+00F7 DIVISION SIGN
    pub const XK_division: KeySym = KeySym(0x00f7);
    /// U+00F8 LATIN SMALL LETTER O WITH STROKE
    pub const XK_oslash: KeySym = KeySym(0x00f8);
    /// U+00F8 LATIN SMALL LETTER O WITH STROKE
    pub const XK_ooblique: KeySym = KeySym(0x00f8);
    /// U+00F9 LATIN SMALL LETTER U WITH GRAVE
    pub const XK_ugrave: KeySym = KeySym(0x00f9);
    /// U+00FA LATIN SMALL LETTER U WITH ACUTE
    pub const XK_uacute: KeySym = KeySym(0x00fa);
    /// U+00FB LATIN SMALL LETTER U WITH CIRCUMFLEX
    pub const XK_ucircumflex: KeySym = KeySym(0x00fb);
    /// U+00FC LATIN SMALL LETTER U WITH DIAERESIS
    pub const XK_udiaeresis: KeySym = KeySym(0x00fc);
    /// U+00FD LATIN SMALL LETTER Y WITH ACUTE
    pub const XK_yacute: KeySym = KeySym(0x00fd);
    /// U+00FE LATIN SMALL LETTER THORN
    pub const XK_thorn: KeySym = KeySym(0x00fe);
    /// U+00FF LATIN SMALL LETTER Y WITH DIAERESIS
    pub const XK_ydiaeresis: KeySym = KeySym(0x0ff);

    // == Latin 2 == //

    /// U+0104 LATIN CAPITAL LETTER A WITH OGONEK
    pub const XK_Aogonek: KeySym = KeySym(0x01a1);
    /// U+02D8 BREVE
    pub const XK_breve: KeySym = KeySym(0x01a2);
    /// U+0141 LATIN CAPITAL LETTER L WITH STROKE
    pub const XK_Lstroke: KeySym = KeySym(0x01a3);
    /// U+013D LATIN CAPITAL LETTER L WITH CARON
    pub const XK_Lcaron: KeySym = KeySym(0x01a5);
    /// U+015A LATIN CAPITAL LETTER S WITH ACUTE
    pub const XK_Sacute: KeySym = KeySym(0x01a6);
    /// U+0160 LATIN CAPITAL LETTER S WITH CARON
    pub const XK_Scaron: KeySym = KeySym(0x01a9);
    /// U+015E LATIN CAPITAL LETTER S WITH CEDILLA
    pub const XK_Scedilla: KeySym = KeySym(0x01aa);
    /// U+0164 LATIN CAPITAL LETTER T WITH CARON
    pub const XK_Tcaron: KeySym = KeySym(0x01ab);
    /// U+0179 LATIN CAPITAL LETTER Z WITH ACUTE
    pub const XK_Zacute: KeySym = KeySym(0x01ac);
    /// U+017D LATIN CAPITAL LETTER Z WITH CARON
    pub const XK_Zcaron: KeySym = KeySym(0x01ae);
    /// U+017B LATIN CAPITAL LETTER Z WITH DOT ABOVE
    pub const XK_Zabovedot: KeySym = KeySym(0x01af);
    /// U+0105 LATIN SMALL LETTER A WITH OGONEK
    pub const XK_aogonek: KeySym = KeySym(0x01b1);
    /// U+02DB OGONEK
    pub const XK_ogonek: KeySym = KeySym(0x01b2);
    /// U+0142 LATIN SMALL LETTER L WITH STROKE
    pub const XK_lstroke: KeySym = KeySym(0x01b3);
    /// U+013E LATIN SMALL LETTER L WITH CARON
    pub const XK_lcaron: KeySym = KeySym(0x01b5);
    /// U+015B LATIN SMALL LETTER S WITH ACUTE
    pub const XK_sacute: KeySym = KeySym(0x01b6);
    /// U+02C7 CARON
    pub const XK_caron: KeySym = KeySym(0x01b7);
    /// U+0161 LATIN SMALL LETTER S WITH CARON
    pub const XK_scaron: KeySym = KeySym(0x01b9);
    /// U+015F LATIN SMALL LETTER S WITH CEDILLA
    pub const XK_scedilla: KeySym = KeySym(0x01ba);
    /// U+0165 LATIN SMALL LETTER T WITH CARON
    pub const XK_tcaron: KeySym = KeySym(0x01bb);
    /// U+017A LATIN SMALL LETTER Z WITH ACUTE
    pub const XK_zacute: KeySym = KeySym(0x01bc);
    /// U+02DD DOUBLE ACUTE ACCENT
    pub const XK_doubleacute: KeySym = KeySym(0x01bd);
    /// U+017E LATIN SMALL LETTER Z WITH CARON
    pub const XK_zcaron: KeySym = KeySym(0x01be);
    /// U+017C LATIN SMALL LETTER Z WITH DOT ABOVE
    pub const XK_zabovedot: KeySym = KeySym(0x01bf);
    /// U+0154 LATIN CAPITAL LETTER R WITH ACUTE
    pub const XK_Racute: KeySym = KeySym(0x01c0);
    /// U+0102 LATIN CAPITAL LETTER A WITH BREVE
    pub const XK_Abreve: KeySym = KeySym(0x01c3);
    /// U+0139 LATIN CAPITAL LETTER L WITH ACUTE
    pub const XK_Lacute: KeySym = KeySym(0x01c5);
    /// U+0106 LATIN CAPITAL LETTER C WITH ACUTE
    pub const XK_Cacute: KeySym = KeySym(0x01c6);
    /// U+010C LATIN CAPITAL LETTER C WITH CARON
    pub const XK_Ccaron: KeySym = KeySym(0x01c8);
    /// U+0118 LATIN CAPITAL LETTER E WITH OGONEK
    pub const XK_Eogonek: KeySym = KeySym(0x01ca);
    /// U+011A LATIN CAPITAL LETTER E WITH CARON
    pub const XK_Ecaron: KeySym = KeySym(0x01cc);
    /// U+010E LATIN CAPITAL LETTER D WITH CARON
    pub const XK_Dcaron: KeySym = KeySym(0x01cf);
    /// U+0110 LATIN CAPITAL LETTER D WITH STROKE
    pub const XK_Dstroke: KeySym = KeySym(0x01d0);
    /// U+0143 LATIN CAPITAL LETTER N WITH ACUTE
    pub const XK_Nacute: KeySym = KeySym(0x01d1);
    /// U+0147 LATIN CAPITAL LETTER N WITH CARON
    pub const XK_Ncaron: KeySym = KeySym(0x01d2);
    /// U+0150 LATIN CAPITAL LETTER O WITH DOUBLE ACUTE
    pub const XK_Odoubleacute: KeySym = KeySym(0x01d5);
    /// U+0158 LATIN CAPITAL LETTER R WITH CARON
    pub const XK_Rcaron: KeySym = KeySym(0x01d8);
    /// U+016E LATIN CAPITAL LETTER U WITH RING ABOVE
    pub const XK_Uring: KeySym = KeySym(0x01d9);
    /// U+0170 LATIN CAPITAL LETTER U WITH DOUBLE ACUTE
    pub const XK_Udoubleacute: KeySym = KeySym(0x01db);
    /// U+0162 LATIN CAPITAL LETTER T WITH CEDILLA
    pub const XK_Tcedilla: KeySym = KeySym(0x01de);
    /// U+0155 LATIN SMALL LETTER R WITH ACUTE
    pub const XK_racute: KeySym = KeySym(0x01e0);
    /// U+0103 LATIN SMALL LETTER A WITH BREVE
    pub const XK_abreve: KeySym = KeySym(0x01e3);
    /// U+013A LATIN SMALL LETTER L WITH ACUTE
    pub const XK_lacute: KeySym = KeySym(0x01e5);
    /// U+0107 LATIN SMALL LETTER C WITH ACUTE
    pub const XK_cacute: KeySym = KeySym(0x01e6);
    /// U+010D LATIN SMALL LETTER C WITH CARON
    pub const XK_ccaron: KeySym = KeySym(0x01e8);
    /// U+0119 LATIN SMALL LETTER E WITH OGONEK
    pub const XK_eogonek: KeySym = KeySym(0x01ea);
    /// U+011B LATIN SMALL LETTER E WITH CARON
    pub const XK_ecaron: KeySym = KeySym(0x01ec);
    /// U+010F LATIN SMALL LETTER D WITH CARON
    pub const XK_dcaron: KeySym = KeySym(0x01ef);
    /// U+0111 LATIN SMALL LETTER D WITH STROKE
    pub const XK_dstroke: KeySym = KeySym(0x01f0);
    /// U+0144 LATIN SMALL LETTER N WITH ACUTE
    pub const XK_nacute: KeySym = KeySym(0x01f1);
    /// U+0148 LATIN SMALL LETTER N WITH CARON
    pub const XK_ncaron: KeySym = KeySym(0x01f2);
    /// U+0151 LATIN SMALL LETTER O WITH DOUBLE ACUTE
    pub const XK_odoubleacute: KeySym = KeySym(0x01f5);
    /// U+0159 LATIN SMALL LETTER R WITH CARON
    pub const XK_rcaron: KeySym = KeySym(0x01f8);
    /// U+016F LATIN SMALL LETTER U WITH RING ABOVE
    pub const XK_uring: KeySym = KeySym(0x01f9);
    /// U+0171 LATIN SMALL LETTER U WITH DOUBLE ACUTE
    pub const XK_udoubleacute: KeySym = KeySym(0x01fb);
    /// U+0163 LATIN SMALL LETTER T WITH CEDILLA
    pub const XK_tcedilla: KeySym = KeySym(0x01fe);
    /// U+02D9 DOT ABOVE
    pub const XK_abovedot: KeySym = KeySym(0x01ff);

    // == Latin 3 == //

    /// U+0126 LATIN CAPITAL LETTER H WITH STROKE
    pub const XK_Hstroke: KeySym = KeySym(0x02a1);
    /// U+0124 LATIN CAPITAL LETTER H WITH CIRCUMFLEX
    pub const XK_Hcircumflex: KeySym = KeySym(0x02a6);
    /// U+0130 LATIN CAPITAL LETTER I WITH DOT ABOVE
    pub const XK_Iabovedot: KeySym = KeySym(0x02a9);
    /// U+011E LATIN CAPITAL LETTER G WITH BREVE
    pub const XK_Gbreve: KeySym = KeySym(0x02ab);
    /// U+0134 LATIN CAPITAL LETTER J WITH CIRCUMFLEX
    pub const XK_Jcircumflex: KeySym = KeySym(0x02ac);
    /// U+0127 LATIN SMALL LETTER H WITH STROKE
    pub const XK_hstroke: KeySym = KeySym(0x02b1);
    /// U+0125 LATIN SMALL LETTER H WITH CIRCUMFLEX
    pub const XK_hcircumflex: KeySym = KeySym(0x02b6);
    /// U+0131 LATIN SMALL LETTER DOTLESS I
    pub const XK_idotless: KeySym = KeySym(0x02b9);
    /// U+011F LATIN SMALL LETTER G WITH BREVE
    pub const XK_gbreve: KeySym = KeySym(0x02bb);
    /// U+0135 LATIN SMALL LETTER J WITH CIRCUMFLEX
    pub const XK_jcircumflex: KeySym = KeySym(0x02bc);
    /// U+010A LATIN CAPITAL LETTER C WITH DOT ABOVE
    pub const XK_Cabovedot: KeySym = KeySym(0x02c5);
    /// U+0108 LATIN CAPITAL LETTER C WITH CIRCUMFLEX
    pub const XK_Ccircumflex: KeySym = KeySym(0x02c6);
    /// U+0120 LATIN CAPITAL LETTER G WITH DOT ABOVE
    pub const XK_Gabovedot: KeySym = KeySym(0x02d5);
    /// U+011C LATIN CAPITAL LETTER G WITH CIRCUMFLEX
    pub const XK_Gcircumflex: KeySym = KeySym(0x02d8);
    /// U+016C LATIN CAPITAL LETTER U WITH BREVE
    pub const XK_Ubreve: KeySym = KeySym(0x02dd);
    /// U+015C LATIN CAPITAL LETTER S WITH CIRCUMFLEX
    pub const XK_Scircumflex: KeySym = KeySym(0x02de);
    /// U+010B LATIN SMALL LETTER C WITH DOT ABOVE
    pub const XK_cabovedot: KeySym = KeySym(0x02e5);
    /// U+0109 LATIN SMALL LETTER C WITH CIRCUMFLEX
    pub const XK_ccircumflex: KeySym = KeySym(0x02e6);
    /// U+0121 LATIN SMALL LETTER G WITH DOT ABOVE
    pub const XK_gabovedot: KeySym = KeySym(0x02f5);
    /// U+011D LATIN SMALL LETTER G WITH CIRCUMFLEX
    pub const XK_gcircumflex: KeySym = KeySym(0x02f8);
    /// U+016D LATIN SMALL LETTER U WITH BREVE
    pub const XK_ubreve: KeySym = KeySym(0x02fd);
    /// U+015D LATIN SMALL LETTER S WITH CIRCUMFLEX
    pub const XK_scircumflex: KeySym = KeySym(0x02fe);

    // == Latin 4 == //

    /// U+0138 LATIN SMALL LETTER KRA
    pub const XK_kra: KeySym = KeySym(0x03a2);
    /// U+0156 LATIN CAPITAL LETTER R WITH CEDILLA
    pub const XK_Rcedilla: KeySym = KeySym(0x03a3);
    /// U+0128 LATIN CAPITAL LETTER I WITH TILDE
    pub const XK_Itilde: KeySym = KeySym(0x03a5);
    /// U+013B LATIN CAPITAL LETTER L WITH CEDILLA
    pub const XK_Lcedilla: KeySym = KeySym(0x03a6);
    /// U+0112 LATIN CAPITAL LETTER E WITH MACRON
    pub const XK_Emacron: KeySym = KeySym(0x03aa);
    /// U+0122 LATIN CAPITAL LETTER G WITH CEDILLA
    pub const XK_Gcedilla: KeySym = KeySym(0x03ab);
    /// U+0166 LATIN CAPITAL LETTER T WITH STROKE
    pub const XK_Tslash: KeySym = KeySym(0x03ac);
    /// U+0157 LATIN SMALL LETTER R WITH CEDILLA
    pub const XK_rcedilla: KeySym = KeySym(0x03b3);
    /// U+0129 LATIN SMALL LETTER I WITH TILDE
    pub const XK_itilde: KeySym = KeySym(0x03b5);
    /// U+013C LATIN SMALL LETTER L WITH CEDILLA
    pub const XK_lcedilla: KeySym = KeySym(0x03b6);
    /// U+0113 LATIN SMALL LETTER E WITH MACRON
    pub const XK_emacron: KeySym = KeySym(0x03ba);
    /// U+0123 LATIN SMALL LETTER G WITH CEDILLA
    pub const XK_gcedilla: KeySym = KeySym(0x03bb);
    /// U+0167 LATIN SMALL LETTER T WITH STROKE
    pub const XK_tslash: KeySym = KeySym(0x03bc);
    /// U+014A LATIN CAPITAL LETTER ENG
    pub const XK_ENG: KeySym = KeySym(0x03bd);
    /// U+014B LATIN SMALL LETTER ENG
    pub const XK_eng: KeySym = KeySym(0x03bf);
    /// U+0100 LATIN CAPITAL LETTER A WITH MACRON
    pub const XK_Amacron: KeySym = KeySym(0x03c0);
    /// U+012E LATIN CAPITAL LETTER I WITH OGONEK
    pub const XK_Iogonek: KeySym = KeySym(0x03c7);
    /// U+0116 LATIN CAPITAL LETTER E WITH DOT ABOVE
    pub const XK_Eabovedot: KeySym = KeySym(0x03cc);
    /// U+012A LATIN CAPITAL LETTER I WITH MACRON
    pub const XK_Imacron: KeySym = KeySym(0x03cf);
    /// U+0145 LATIN CAPITAL LETTER N WITH CEDILLA
    pub const XK_Ncedilla: KeySym = KeySym(0x03d1);
    /// U+014C LATIN CAPITAL LETTER O WITH MACRON
    pub const XK_Omacron: KeySym = KeySym(0x03d2);
    /// U+0136 LATIN CAPITAL LETTER K WITH CEDILLA
    pub const XK_Kcedilla: KeySym = KeySym(0x03d3);
    /// U+0172 LATIN CAPITAL LETTER U WITH OGONEK
    pub const XK_Uogonek: KeySym = KeySym(0x03d9);
    /// U+0168 LATIN CAPITAL LETTER U WITH TILDE
    pub const XK_Utilde: KeySym = KeySym(0x03dd);
    /// U+016A LATIN CAPITAL LETTER U WITH MACRON
    pub const XK_Umacron: KeySym = KeySym(0x03de);
    /// U+0101 LATIN SMALL LETTER A WITH MACRON
    pub const XK_amacron: KeySym = KeySym(0x03e0);
    /// U+012F LATIN SMALL LETTER I WITH OGONEK
    pub const XK_iogonek: KeySym = KeySym(0x03e7);
    /// U+0117 LATIN SMALL LETTER E WITH DOT ABOVE
    pub const XK_eabovedot: KeySym = KeySym(0x03ec);
    /// U+012B LATIN SMALL LETTER I WITH MACRON
    pub const XK_imacron: KeySym = KeySym(0x03ef);
    /// U+0146 LATIN SMALL LETTER N WITH CEDILLA
    pub const XK_ncedilla: KeySym = KeySym(0x03f1);
    /// U+014D LATIN SMALL LETTER O WITH MACRON
    pub const XK_omacron: KeySym = KeySym(0x03f2);
    /// U+0137 LATIN SMALL LETTER K WITH CEDILLA
    pub const XK_kcedilla: KeySym = KeySym(0x03f3);
    /// U+0173 LATIN SMALL LETTER U WITH OGONEK
    pub const XK_uogonek: KeySym = KeySym(0x03f9);
    /// U+0169 LATIN SMALL LETTER U WITH TILDE
    pub const XK_utilde: KeySym = KeySym(0x03fd);
    /// U+016B LATIN SMALL LETTER U WITH MACRON
    pub const XK_umacron: KeySym = KeySym(0x03fe);

    // == Latin 8 == //

    /// U+0174 LATIN CAPITAL LETTER W WITH CIRCUMFLEX
    pub const XK_Wcircumflex: KeySym = KeySym(0x1000174);
    /// U+0175 LATIN SMALL LETTER W WITH CIRCUMFLEX
    pub const XK_wcircumflex: KeySym = KeySym(0x1000175);
    /// U+0176 LATIN CAPITAL LETTER Y WITH CIRCUMFLEX
    pub const XK_Ycircumflex: KeySym = KeySym(0x1000176);
    /// U+0177 LATIN SMALL LETTER Y WITH CIRCUMFLEX
    pub const XK_ycircumflex: KeySym = KeySym(0x1000177);
    /// U+1E02 LATIN CAPITAL LETTER B WITH DOT ABOVE
    pub const XK_Babovedot: KeySym = KeySym(0x1001e02);
    /// U+1E03 LATIN SMALL LETTER B WITH DOT ABOVE
    pub const XK_babovedot: KeySym = KeySym(0x1001e03);
    /// U+1E0A LATIN CAPITAL LETTER D WITH DOT ABOVE
    pub const XK_Dabovedot: KeySym = KeySym(0x1001e0a);
    /// U+1E0B LATIN SMALL LETTER D WITH DOT ABOVE
    pub const XK_dabovedot: KeySym = KeySym(0x1001e0b);
    /// U+1E1E LATIN CAPITAL LETTER F WITH DOT ABOVE
    pub const XK_Fabovedot: KeySym = KeySym(0x1001e1e);
    /// U+1E1F LATIN SMALL LETTER F WITH DOT ABOVE
    pub const XK_fabovedot: KeySym = KeySym(0x1001e1f);
    /// U+1E40 LATIN CAPITAL LETTER M WITH DOT ABOVE
    pub const XK_Mabovedot: KeySym = KeySym(0x1001e40);
    /// U+1E41 LATIN SMALL LETTER M WITH DOT ABOVE
    pub const XK_mabovedot: KeySym = KeySym(0x1001e41);
    /// U+1E56 LATIN CAPITAL LETTER P WITH DOT ABOVE
    pub const XK_Pabovedot: KeySym = KeySym(0x1001e56);
    /// U+1E57 LATIN SMALL LETTER P WITH DOT ABOVE
    pub const XK_pabovedot: KeySym = KeySym(0x1001e57);
    /// U+1E60 LATIN CAPITAL LETTER S WITH DOT ABOVE
    pub const XK_Sabovedot: KeySym = KeySym(0x1001e60);
    /// U+1E61 LATIN SMALL LETTER S WITH DOT ABOVE
    pub const XK_sabovedot: KeySym = KeySym(0x1001e61);
    /// U+1E6A LATIN CAPITAL LETTER T WITH DOT ABOVE
    pub const XK_Tabovedot: KeySym = KeySym(0x1001e6a);
    /// U+1E6B LATIN SMALL LETTER T WITH DOT ABOVE
    pub const XK_tabovedot: KeySym = KeySym(0x1001e6b);
    /// U+1E80 LATIN CAPITAL LETTER W WITH GRAVE
    pub const XK_Wgrave: KeySym = KeySym(0x1001e80);
    /// U+1E81 LATIN SMALL LETTER W WITH GRAVE
    pub const XK_wgrave: KeySym = KeySym(0x1001e81);
    /// U+1E82 LATIN CAPITAL LETTER W WITH ACUTE
    pub const XK_Wacute: KeySym = KeySym(0x1001e82);
    /// U+1E83 LATIN SMALL LETTER W WITH ACUTE
    pub const XK_wacute: KeySym = KeySym(0x1001e83);
    /// U+1E84 LATIN CAPITAL LETTER W WITH DIAERESIS
    pub const XK_Wdiaeresis: KeySym = KeySym(0x1001e84);
    /// U+1E85 LATIN SMALL LETTER W WITH DIAERESIS
    pub const XK_wdiaeresis: KeySym = KeySym(0x1001e85);
    /// U+1EF2 LATIN CAPITAL LETTER Y WITH GRAVE
    pub const XK_Ygrave: KeySym = KeySym(0x1001ef2);
    /// U+1EF3 LATIN SMALL LETTER Y WITH GRAVE
    pub const XK_ygrave: KeySym = KeySym(0x1001ef3);

    // == Katakana == //

    /// U+203E OVERLINE
    pub const XK_overline: KeySym = KeySym(0x047e);
    /// U+3002 IDEOGRAPHIC FULL STOP
    pub const XK_kana_fullstop: KeySym = KeySym(0x04a1);
    /// U+300C LEFT CORNER BRACKET
    pub const XK_kana_openingbracket: KeySym = KeySym(0x04a2);
    /// U+300D RIGHT CORNER BRACKET
    pub const XK_kana_closingbracket: KeySym = KeySym(0x04a3);
    /// U+3001 IDEOGRAPHIC COMMA
    pub const XK_kana_comma: KeySym = KeySym(0x04a4);
    /// U+30FB KATAKANA MIDDLE DOT
    pub const XK_kana_conjunctive: KeySym = KeySym(0x04a5);
    /// U+30F2 KATAKANA LETTER WO
    pub const XK_kana_WO: KeySym = KeySym(0x04a6);
    /// U+30A1 KATAKANA LETTER SMALL A
    pub const XK_kana_a: KeySym = KeySym(0x04a7);
    /// U+30A3 KATAKANA LETTER SMALL I
    pub const XK_kana_i: KeySym = KeySym(0x04a8);
    /// U+30A5 KATAKANA LETTER SMALL U
    pub const XK_kana_u: KeySym = KeySym(0x04a9);
    /// U+30A7 KATAKANA LETTER SMALL E
    pub const XK_kana_e: KeySym = KeySym(0x04aa);
    /// U+30A9 KATAKANA LETTER SMALL O
    pub const XK_kana_o: KeySym = KeySym(0x04ab);
    /// U+30E3 KATAKANA LETTER SMALL YA
    pub const XK_kana_ya: KeySym = KeySym(0x04ac);
    /// U+30E5 KATAKANA LETTER SMALL YU
    pub const XK_kana_yu: KeySym = KeySym(0x04ad);
    /// U+30E7 KATAKANA LETTER SMALL YO
    pub const XK_kana_yo: KeySym = KeySym(0x04ae);
    /// U+30C3 KATAKANA LETTER SMALL TU
    pub const XK_kana_tsu: KeySym = KeySym(0x04af);
    /// U+30FC KATAKANA-HIRAGANA PROLONGED SOUND MARK
    pub const XK_prolongedsound: KeySym = KeySym(0x04b0);
    /// U+30A2 KATAKANA LETTER A
    pub const XK_kana_A: KeySym = KeySym(0x04b1);
    /// U+30A4 KATAKANA LETTER I
    pub const XK_kana_I: KeySym = KeySym(0x04b2);
    /// U+30A6 KATAKANA LETTER U
    pub const XK_kana_U: KeySym = KeySym(0x04b3);
    /// U+30A8 KATAKANA LETTER E
    pub const XK_kana_E: KeySym = KeySym(0x04b4);
    /// U+30AA KATAKANA LETTER O
    pub const XK_kana_O: KeySym = KeySym(0x04b5);
    /// U+30AB KATAKANA LETTER KA
    pub const XK_kana_KA: KeySym = KeySym(0x04b6);
    /// U+30AD KATAKANA LETTER KI
    pub const XK_kana_KI: KeySym = KeySym(0x04b7);
    /// U+30AF KATAKANA LETTER KU
    pub const XK_kana_KU: KeySym = KeySym(0x04b8);
    /// U+30B1 KATAKANA LETTER KE
    pub const XK_kana_KE: KeySym = KeySym(0x04b9);
    /// U+30B3 KATAKANA LETTER KO
    pub const XK_kana_KO: KeySym = KeySym(0x04ba);
    /// U+30B5 KATAKANA LETTER SA
    pub const XK_kana_SA: KeySym = KeySym(0x04bb);
    /// U+30B7 KATAKANA LETTER SI
    pub const XK_kana_SHI: KeySym = KeySym(0x04bc);
    /// U+30B9 KATAKANA LETTER SU
    pub const XK_kana_SU: KeySym = KeySym(0x04bd);
    /// U+30BB KATAKANA LETTER SE
    pub const XK_kana_SE: KeySym = KeySym(0x04be);
    /// U+30BD KATAKANA LETTER SO
    pub const XK_kana_SO: KeySym = KeySym(0x04bf);
    /// U+30BF KATAKANA LETTER TA
    pub const XK_kana_TA: KeySym = KeySym(0x04c0);
    /// U+30C1 KATAKANA LETTER TI
    pub const XK_kana_CHI: KeySym = KeySym(0x04c1);
    /// U+30C4 KATAKANA LETTER TU
    pub const XK_kana_TSU: KeySym = KeySym(0x04c2);
    /// U+30C6 KATAKANA LETTER TE
    pub const XK_kana_TE: KeySym = KeySym(0x04c3);
    /// U+30C8 KATAKANA LETTER TO
    pub const XK_kana_TO: KeySym = KeySym(0x04c4);
    /// U+30CA KATAKANA LETTER NA
    pub const XK_kana_NA: KeySym = KeySym(0x04c5);
    /// U+30CB KATAKANA LETTER NI
    pub const XK_kana_NI: KeySym = KeySym(0x04c6);
    /// U+30CC KATAKANA LETTER NU
    pub const XK_kana_NU: KeySym = KeySym(0x04c7);
    /// U+30CD KATAKANA LETTER NE
    pub const XK_kana_NE: KeySym = KeySym(0x04c8);
    /// U+30CE KATAKANA LETTER NO
    pub const XK_kana_NO: KeySym = KeySym(0x04c9);
    /// U+30CF KATAKANA LETTER HA
    pub const XK_kana_HA: KeySym = KeySym(0x04ca);
    /// U+30D2 KATAKANA LETTER HI
    pub const XK_kana_HI: KeySym = KeySym(0x04cb);
    /// U+30D5 KATAKANA LETTER HU
    pub const XK_kana_FU: KeySym = KeySym(0x04cc);
    /// U+30D8 KATAKANA LETTER HE
    pub const XK_kana_HE: KeySym = KeySym(0x04cd);
    /// U+30DB KATAKANA LETTER HO
    pub const XK_kana_HO: KeySym = KeySym(0x04ce);
    /// U+30DE KATAKANA LETTER MA
    pub const XK_kana_MA: KeySym = KeySym(0x04cf);
    /// U+30DF KATAKANA LETTER MI
    pub const XK_kana_MI: KeySym = KeySym(0x04d0);
    /// U+30E0 KATAKANA LETTER MU
    pub const XK_kana_MU: KeySym = KeySym(0x04d1);
    /// U+30E1 KATAKANA LETTER ME
    pub const XK_kana_ME: KeySym = KeySym(0x04d2);
    /// U+30E2 KATAKANA LETTER MO
    pub const XK_kana_MO: KeySym = KeySym(0x04d3);
    /// U+30E4 KATAKANA LETTER YA
    pub const XK_kana_YA: KeySym = KeySym(0x04d4);
    /// U+30E6 KATAKANA LETTER YU
    pub const XK_kana_YU: KeySym = KeySym(0x04d5);
    /// U+30E8 KATAKANA LETTER YO
    pub const XK_kana_YO: KeySym = KeySym(0x04d6);
    /// U+30E9 KATAKANA LETTER RA
    pub const XK_kana_RA: KeySym = KeySym(0x04d7);
    /// U+30EA KATAKANA LETTER RI
    pub const XK_kana_RI: KeySym = KeySym(0x04d8);
    /// U+30EB KATAKANA LETTER RU
    pub const XK_kana_RU: KeySym = KeySym(0x04d9);
    /// U+30EC KATAKANA LETTER RE
    pub const XK_kana_RE: KeySym = KeySym(0x04da);
    /// U+30ED KATAKANA LETTER RO
    pub const XK_kana_RO: KeySym = KeySym(0x04db);
    /// U+30EF KATAKANA LETTER WA
    pub const XK_kana_WA: KeySym = KeySym(0x04dc);
    /// U+30F3 KATAKANA LETTER N
    pub const XK_kana_N: KeySym = KeySym(0x04dd);
    /// U+309B KATAKANA-HIRAGANA VOICED SOUND MARK
    pub const XK_voicedsound: KeySym = KeySym(0x04de);
    /// U+309C KATAKANA-HIRAGANA SEMI-VOICED SOUND MARK
    pub const XK_semivoicedsound: KeySym = KeySym(0x04df);
    /// Alias for XK_Mode_switch
    pub const XK_kana_switch: KeySym = KeySym(0xff7e);

    // == Arabic == //

    /// U+06F0 EXTENDED ARABIC-INDIC DIGIT ZERO
    pub const XK_Farsi_0: KeySym = KeySym(0x10006f0);
    /// U+06F1 EXTENDED ARABIC-INDIC DIGIT ONE
    pub const XK_Farsi_1: KeySym = KeySym(0x10006f1);
    /// U+06F2 EXTENDED ARABIC-INDIC DIGIT TWO
    pub const XK_Farsi_2: KeySym = KeySym(0x10006f2);
    /// U+06F3 EXTENDED ARABIC-INDIC DIGIT THREE
    pub const XK_Farsi_3: KeySym = KeySym(0x10006f3);
    /// U+06F4 EXTENDED ARABIC-INDIC DIGIT FOUR
    pub const XK_Farsi_4: KeySym = KeySym(0x10006f4);
    /// U+06F5 EXTENDED ARABIC-INDIC DIGIT FIVE
    pub const XK_Farsi_5: KeySym = KeySym(0x10006f5);
    /// U+06F6 EXTENDED ARABIC-INDIC DIGIT SIX
    pub const XK_Farsi_6: KeySym = KeySym(0x10006f6);
    /// U+06F7 EXTENDED ARABIC-INDIC DIGIT SEVEN
    pub const XK_Farsi_7: KeySym = KeySym(0x10006f7);
    /// U+06F8 EXTENDED ARABIC-INDIC DIGIT EIGHT
    pub const XK_Farsi_8: KeySym = KeySym(0x10006f8);
    /// U+06F9 EXTENDED ARABIC-INDIC DIGIT NINE
    pub const XK_Farsi_9: KeySym = KeySym(0x10006f9);
    /// U+066A ARABIC PERCENT SIGN
    pub const XK_Arabic_percent: KeySym = KeySym(0x100066a);
    /// U+0670 ARABIC LETTER SUPERSCRIPT ALEF
    pub const XK_Arabic_superscript_alef: KeySym = KeySym(0x1000670);
    /// U+0679 ARABIC LETTER TTEH
    pub const XK_Arabic_tteh: KeySym = KeySym(0x1000679);
    /// U+067E ARABIC LETTER PEH
    pub const XK_Arabic_peh: KeySym = KeySym(0x100067e);
    /// U+0686 ARABIC LETTER TCHEH
    pub const XK_Arabic_tcheh: KeySym = KeySym(0x1000686);
    /// U+0688 ARABIC LETTER DDAL
    pub const XK_Arabic_ddal: KeySym = KeySym(0x1000688);
    /// U+0691 ARABIC LETTER RREH
    pub const XK_Arabic_rreh: KeySym = KeySym(0x1000691);
    /// U+060C ARABIC COMMA
    pub const XK_Arabic_comma: KeySym = KeySym(0x05ac);
    /// U+06D4 ARABIC FULL STOP
    pub const XK_Arabic_fullstop: KeySym = KeySym(0x10006d4);
    /// U+0660 ARABIC-INDIC DIGIT ZERO
    pub const XK_Arabic_0: KeySym = KeySym(0x1000660);
    /// U+0661 ARABIC-INDIC DIGIT ONE
    pub const XK_Arabic_1: KeySym = KeySym(0x1000661);
    /// U+0662 ARABIC-INDIC DIGIT TWO
    pub const XK_Arabic_2: KeySym = KeySym(0x1000662);
    /// U+0663 ARABIC-INDIC DIGIT THREE
    pub const XK_Arabic_3: KeySym = KeySym(0x1000663);
    /// U+0664 ARABIC-INDIC DIGIT FOUR
    pub const XK_Arabic_4: KeySym = KeySym(0x1000664);
    /// U+0665 ARABIC-INDIC DIGIT FIVE
    pub const XK_Arabic_5: KeySym = KeySym(0x1000665);
    /// U+0666 ARABIC-INDIC DIGIT SIX
    pub const XK_Arabic_6: KeySym = KeySym(0x1000666);
    /// U+0667 ARABIC-INDIC DIGIT SEVEN
    pub const XK_Arabic_7: KeySym = KeySym(0x1000667);
    /// U+0668 ARABIC-INDIC DIGIT EIGHT
    pub const XK_Arabic_8: KeySym = KeySym(0x1000668);
    /// U+0669 ARABIC-INDIC DIGIT NINE
    pub const XK_Arabic_9: KeySym = KeySym(0x1000669);
    /// U+061B ARABIC SEMICOLON
    pub const XK_Arabic_semicolon: KeySym = KeySym(0x05bb);
    /// U+061F ARABIC QUESTION MARK
    pub const XK_Arabic_question_mark: KeySym = KeySym(0x05bf);
    /// U+0621 ARABIC LETTER HAMZA
    pub const XK_Arabic_hamza: KeySym = KeySym(0x05c1);
    /// U+0622 ARABIC LETTER ALEF WITH MADDA ABOVE
    pub const XK_Arabic_maddaonalef: KeySym = KeySym(0x05c2);
    /// U+0623 ARABIC LETTER ALEF WITH HAMZA ABOVE
    pub const XK_Arabic_hamzaonalef: KeySym = KeySym(0x05c3);
    /// U+0624 ARABIC LETTER WAW WITH HAMZA ABOVE
    pub const XK_Arabic_hamzaonwaw: KeySym = KeySym(0x05c4);
    /// U+0625 ARABIC LETTER ALEF WITH HAMZA BELOW
    pub const XK_Arabic_hamzaunderalef: KeySym = KeySym(0x05c5);
    /// U+0626 ARABIC LETTER YEH WITH HAMZA ABOVE
    pub const XK_Arabic_hamzaonyeh: KeySym = KeySym(0x05c6);
    /// U+0627 ARABIC LETTER ALEF
    pub const XK_Arabic_alef: KeySym = KeySym(0x05c7);
    /// U+0628 ARABIC LETTER BEH
    pub const XK_Arabic_beh: KeySym = KeySym(0x05c8);
    /// U+0629 ARABIC LETTER TEH MARBUTA
    pub const XK_Arabic_tehmarbuta: KeySym = KeySym(0x05c9);
    /// U+062A ARABIC LETTER TEH
    pub const XK_Arabic_teh: KeySym = KeySym(0x05ca);
    /// U+062B ARABIC LETTER THEH
    pub const XK_Arabic_theh: KeySym = KeySym(0x05cb);
    /// U+062C ARABIC LETTER JEEM
    pub const XK_Arabic_jeem: KeySym = KeySym(0x05cc);
    /// U+062D ARABIC LETTER HAH
    pub const XK_Arabic_hah: KeySym = KeySym(0x05cd);
    /// U+062E ARABIC LETTER KHAH
    pub const XK_Arabic_khah: KeySym = KeySym(0x05ce);
    /// U+062F ARABIC LETTER DAL
    pub const XK_Arabic_dal: KeySym = KeySym(0x05cf);
    /// U+0630 ARABIC LETTER THAL
    pub const XK_Arabic_thal: KeySym = KeySym(0x05d0);
    /// U+0631 ARABIC LETTER REH
    pub const XK_Arabic_ra: KeySym = KeySym(0x05d1);
    /// U+0632 ARABIC LETTER ZAIN
    pub const XK_Arabic_zain: KeySym = KeySym(0x05d2);
    /// U+0633 ARABIC LETTER SEEN
    pub const XK_Arabic_seen: KeySym = KeySym(0x05d3);
    /// U+0634 ARABIC LETTER SHEEN
    pub const XK_Arabic_sheen: KeySym = KeySym(0x05d4);
    /// U+0635 ARABIC LETTER SAD
    pub const XK_Arabic_sad: KeySym = KeySym(0x05d5);
    /// U+0636 ARABIC LETTER DAD
    pub const XK_Arabic_dad: KeySym = KeySym(0x05d6);
    /// U+0637 ARABIC LETTER TAH
    pub const XK_Arabic_tah: KeySym = KeySym(0x05d7);
    /// U+0638 ARABIC LETTER ZAH
    pub const XK_Arabic_zah: KeySym = KeySym(0x05d8);
    /// U+0639 ARABIC LETTER AIN
    pub const XK_Arabic_ain: KeySym = KeySym(0x05d9);
    /// U+063A ARABIC LETTER GHAIN
    pub const XK_Arabic_ghain: KeySym = KeySym(0x05da);
    /// U+0640 ARABIC TATWEEL
    pub const XK_Arabic_tatweel: KeySym = KeySym(0x05e0);
    /// U+0641 ARABIC LETTER FEH
    pub const XK_Arabic_feh: KeySym = KeySym(0x05e1);
    /// U+0642 ARABIC LETTER QAF
    pub const XK_Arabic_qaf: KeySym = KeySym(0x05e2);
    /// U+0643 ARABIC LETTER KAF
    pub const XK_Arabic_kaf: KeySym = KeySym(0x05e3);
    /// U+0644 ARABIC LETTER LAM
    pub const XK_Arabic_lam: KeySym = KeySym(0x05e4);
    /// U+0645 ARABIC LETTER MEEM
    pub const XK_Arabic_meem: KeySym = KeySym(0x05e5);
    /// U+0646 ARABIC LETTER NOON
    pub const XK_Arabic_noon: KeySym = KeySym(0x05e6);
    /// U+0647 ARABIC LETTER HEH
    pub const XK_Arabic_ha: KeySym = KeySym(0x05e7);
    /// U+0648 ARABIC LETTER WAW
    pub const XK_Arabic_waw: KeySym = KeySym(0x05e8);
    /// U+0649 ARABIC LETTER ALEF MAKSURA
    pub const XK_Arabic_alefmaksura: KeySym = KeySym(0x05e9);
    /// U+064A ARABIC LETTER YEH
    pub const XK_Arabic_yeh: KeySym = KeySym(0x05ea);
    /// U+064B ARABIC FATHATAN
    pub const XK_Arabic_fathatan: KeySym = KeySym(0x05eb);
    /// U+064C ARABIC DAMMATAN
    pub const XK_Arabic_dammatan: KeySym = KeySym(0x05ec);
    /// U+064D ARABIC KASRATAN
    pub const XK_Arabic_kasratan: KeySym = KeySym(0x05ed);
    /// U+064E ARABIC FATHA
    pub const XK_Arabic_fatha: KeySym = KeySym(0x05ee);
    /// U+064F ARABIC DAMMA
    pub const XK_Arabic_damma: KeySym = KeySym(0x05ef);
    /// U+0650 ARABIC KASRA
    pub const XK_Arabic_kasra: KeySym = KeySym(0x05f0);
    /// U+0651 ARABIC SHADDA
    pub const XK_Arabic_shadda: KeySym = KeySym(0x05f1);
    /// U+0652 ARABIC SUKUN
    pub const XK_Arabic_sukun: KeySym = KeySym(0x05f2);
    /// U+0653 ARABIC MADDAH ABOVE
    pub const XK_Arabic_madda_above: KeySym = KeySym(0x1000653);
    /// U+0654 ARABIC HAMZA ABOVE
    pub const XK_Arabic_hamza_above: KeySym = KeySym(0x1000654);
    /// U+0655 ARABIC HAMZA BELOW
    pub const XK_Arabic_hamza_below: KeySym = KeySym(0x1000655);
    /// U+0698 ARABIC LETTER JEH
    pub const XK_Arabic_jeh: KeySym = KeySym(0x1000698);
    /// U+06A4 ARABIC LETTER VEH
    pub const XK_Arabic_veh: KeySym = KeySym(0x10006a4);
    /// U+06A9 ARABIC LETTER KEHEH
    pub const XK_Arabic_keheh: KeySym = KeySym(0x10006a9);
    /// U+06AF ARABIC LETTER GAF
    pub const XK_Arabic_gaf: KeySym = KeySym(0x10006af);
    /// U+06BA ARABIC LETTER NOON GHUNNA
    pub const XK_Arabic_noon_ghunna: KeySym = KeySym(0x10006ba);
    /// U+06BE ARABIC LETTER HEH DOACHASHMEE
    pub const XK_Arabic_heh_doachashmee: KeySym = KeySym(0x10006be);
    /// U+06CC ARABIC LETTER FARSI YEH
    pub const XK_Arabic_farsi_yeh: KeySym = KeySym(0x10006cc);
    /// U+06D2 ARABIC LETTER YEH BARREE
    pub const XK_Arabic_yeh_baree: KeySym = KeySym(0x10006d2);
    /// U+06C1 ARABIC LETTER HEH GOAL
    pub const XK_Arabic_heh_goal: KeySym = KeySym(0x10006c1);
    /// Alias for XK_Mode_switch
    pub const XK_Arabic_switch: KeySym = KeySym(0xff7e);

    // == Cyrillic == //

    /// U+0492 CYRILLIC CAPITAL LETTER GHE WITH STROKE
    pub const XK_Cyrillic_GHE_bar: KeySym = KeySym(0x1000492);
    /// U+0493 CYRILLIC SMALL LETTER GHE WITH STROKE
    pub const XK_Cyrillic_ghe_bar: KeySym = KeySym(0x1000493);
    /// U+0496 CYRILLIC CAPITAL LETTER ZHE WITH DESCENDER
    pub const XK_Cyrillic_ZHE_descender: KeySym = KeySym(0x1000496);
    /// U+0497 CYRILLIC SMALL LETTER ZHE WITH DESCENDER
    pub const XK_Cyrillic_zhe_descender: KeySym = KeySym(0x1000497);
    /// U+049A CYRILLIC CAPITAL LETTER KA WITH DESCENDER
    pub const XK_Cyrillic_KA_descender: KeySym = KeySym(0x100049a);
    /// U+049B CYRILLIC SMALL LETTER KA WITH DESCENDER
    pub const XK_Cyrillic_ka_descender: KeySym = KeySym(0x100049b);
    /// U+049C CYRILLIC CAPITAL LETTER KA WITH VERTICAL STROKE
    pub const XK_Cyrillic_KA_vertstroke: KeySym = KeySym(0x100049c);
    /// U+049D CYRILLIC SMALL LETTER KA WITH VERTICAL STROKE
    pub const XK_Cyrillic_ka_vertstroke: KeySym = KeySym(0x100049d);
    /// U+04A2 CYRILLIC CAPITAL LETTER EN WITH DESCENDER
    pub const XK_Cyrillic_EN_descender: KeySym = KeySym(0x10004a2);
    /// U+04A3 CYRILLIC SMALL LETTER EN WITH DESCENDER
    pub const XK_Cyrillic_en_descender: KeySym = KeySym(0x10004a3);
    /// U+04AE CYRILLIC CAPITAL LETTER STRAIGHT U
    pub const XK_Cyrillic_U_straight: KeySym = KeySym(0x10004ae);
    /// U+04AF CYRILLIC SMALL LETTER STRAIGHT U
    pub const XK_Cyrillic_u_straight: KeySym = KeySym(0x10004af);
    /// U+04B0 CYRILLIC CAPITAL LETTER STRAIGHT U WITH STROKE
    pub const XK_Cyrillic_U_straight_bar: KeySym = KeySym(0x10004b0);
    /// U+04B1 CYRILLIC SMALL LETTER STRAIGHT U WITH STROKE
    pub const XK_Cyrillic_u_straight_bar: KeySym = KeySym(0x10004b1);
    /// U+04B2 CYRILLIC CAPITAL LETTER HA WITH DESCENDER
    pub const XK_Cyrillic_HA_descender: KeySym = KeySym(0x10004b2);
    /// U+04B3 CYRILLIC SMALL LETTER HA WITH DESCENDER
    pub const XK_Cyrillic_ha_descender: KeySym = KeySym(0x10004b3);
    /// U+04B6 CYRILLIC CAPITAL LETTER CHE WITH DESCENDER
    pub const XK_Cyrillic_CHE_descender: KeySym = KeySym(0x10004b6);
    /// U+04B7 CYRILLIC SMALL LETTER CHE WITH DESCENDER
    pub const XK_Cyrillic_che_descender: KeySym = KeySym(0x10004b7);
    /// U+04B8 CYRILLIC CAPITAL LETTER CHE WITH VERTICAL STROKE
    pub const XK_Cyrillic_CHE_vertstroke: KeySym = KeySym(0x10004b8);
    /// U+04B9 CYRILLIC SMALL LETTER CHE WITH VERTICAL STROKE
    pub const XK_Cyrillic_che_vertstroke: KeySym = KeySym(0x10004b9);
    /// U+04BA CYRILLIC CAPITAL LETTER SHHA
    pub const XK_Cyrillic_SHHA: KeySym = KeySym(0x10004ba);
    /// U+04BB CYRILLIC SMALL LETTER SHHA
    pub const XK_Cyrillic_shha: KeySym = KeySym(0x10004bb);
    /// U+04D8 CYRILLIC CAPITAL LETTER SCHWA
    pub const XK_Cyrillic_SCHWA: KeySym = KeySym(0x10004d8);
    /// U+04D9 CYRILLIC SMALL LETTER SCHWA
    pub const XK_Cyrillic_schwa: KeySym = KeySym(0x10004d9);
    /// U+04E2 CYRILLIC CAPITAL LETTER I WITH MACRON
    pub const XK_Cyrillic_I_macron: KeySym = KeySym(0x10004e2);
    /// U+04E3 CYRILLIC SMALL LETTER I WITH MACRON
    pub const XK_Cyrillic_i_macron: KeySym = KeySym(0x10004e3);
    /// U+04E8 CYRILLIC CAPITAL LETTER BARRED O
    pub const XK_Cyrillic_O_bar: KeySym = KeySym(0x10004e8);
    /// U+04E9 CYRILLIC SMALL LETTER BARRED O
    pub const XK_Cyrillic_o_bar: KeySym = KeySym(0x10004e9);
    /// U+04EE CYRILLIC CAPITAL LETTER U WITH MACRON
    pub const XK_Cyrillic_U_macron: KeySym = KeySym(0x10004ee);
    /// U+04EF CYRILLIC SMALL LETTER U WITH MACRON
    pub const XK_Cyrillic_u_macron: KeySym = KeySym(0x10004ef);
    /// U+0452 CYRILLIC SMALL LETTER DJE
    pub const XK_Serbian_dje: KeySym = KeySym(0x06a1);
    /// U+0453 CYRILLIC SMALL LETTER GJE
    pub const XK_Macedonia_gje: KeySym = KeySym(0x06a2);
    /// U+0451 CYRILLIC SMALL LETTER IO
    pub const XK_Cyrillic_io: KeySym = KeySym(0x06a3);
    /// U+0454 CYRILLIC SMALL LETTER UKRAINIAN IE
    pub const XK_Ukrainian_ie: KeySym = KeySym(0x06a4);
    /// U+0455 CYRILLIC SMALL LETTER DZE
    pub const XK_Macedonia_dse: KeySym = KeySym(0x06a5);
    /// U+0456 CYRILLIC SMALL LETTER BYELORUSSIAN-UKRAINIAN I
    pub const XK_Ukrainian_i: KeySym = KeySym(0x06a6);
    /// U+0457 CYRILLIC SMALL LETTER YI
    pub const XK_Ukrainian_yi: KeySym = KeySym(0x06a7);
    /// U+0458 CYRILLIC SMALL LETTER JE
    pub const XK_Cyrillic_je: KeySym = KeySym(0x06a8);
    /// U+0459 CYRILLIC SMALL LETTER LJE
    pub const XK_Cyrillic_lje: KeySym = KeySym(0x06a9);
    /// U+045A CYRILLIC SMALL LETTER NJE
    pub const XK_Cyrillic_nje: KeySym = KeySym(0x06aa);
    /// U+045B CYRILLIC SMALL LETTER TSHE
    pub const XK_Serbian_tshe: KeySym = KeySym(0x06ab);
    /// U+045C CYRILLIC SMALL LETTER KJE
    pub const XK_Macedonia_kje: KeySym = KeySym(0x06ac);
    /// U+0491 CYRILLIC SMALL LETTER GHE WITH UPTURN
    pub const XK_Ukrainian_ghe_with_upturn: KeySym = KeySym(0x06ad);
    /// U+045E CYRILLIC SMALL LETTER SHORT U
    pub const XK_Byelorussian_shortu: KeySym = KeySym(0x06ae);
    /// U+045F CYRILLIC SMALL LETTER DZHE
    pub const XK_Cyrillic_dzhe: KeySym = KeySym(0x06af);
    /// U+2116 NUMERO SIGN
    pub const XK_numerosign: KeySym = KeySym(0x06b0);
    /// U+0402 CYRILLIC CAPITAL LETTER DJE
    pub const XK_Serbian_DJE: KeySym = KeySym(0x06b1);
    /// U+0403 CYRILLIC CAPITAL LETTER GJE
    pub const XK_Macedonia_GJE: KeySym = KeySym(0x06b2);
    /// U+0401 CYRILLIC CAPITAL LETTER IO
    pub const XK_Cyrillic_IO: KeySym = KeySym(0x06b3);
    /// U+0404 CYRILLIC CAPITAL LETTER UKRAINIAN IE
    pub const XK_Ukrainian_IE: KeySym = KeySym(0x06b4);
    /// U+0405 CYRILLIC CAPITAL LETTER DZE
    pub const XK_Macedonia_DSE: KeySym = KeySym(0x06b5);
    /// U+0406 CYRILLIC CAPITAL LETTER BYELORUSSIAN-UKRAINIAN I
    pub const XK_Ukrainian_I: KeySym = KeySym(0x06b6);
    /// U+0407 CYRILLIC CAPITAL LETTER YI
    pub const XK_Ukrainian_YI: KeySym = KeySym(0x06b7);
    /// U+0408 CYRILLIC CAPITAL LETTER JE
    pub const XK_Cyrillic_JE: KeySym = KeySym(0x06b8);
    /// U+0409 CYRILLIC CAPITAL LETTER LJE
    pub const XK_Cyrillic_LJE: KeySym = KeySym(0x06b9);
    /// U+040A CYRILLIC CAPITAL LETTER NJE
    pub const XK_Cyrillic_NJE: KeySym = KeySym(0x06ba);
    /// U+040B CYRILLIC CAPITAL LETTER TSHE
    pub const XK_Serbian_TSHE: KeySym = KeySym(0x06bb);
    /// U+040C CYRILLIC CAPITAL LETTER KJE
    pub const XK_Macedonia_KJE: KeySym = KeySym(0x06bc);
    /// U+0490 CYRILLIC CAPITAL LETTER GHE WITH UPTURN
    pub const XK_Ukrainian_GHE_WITH_UPTURN: KeySym = KeySym(0x06bd);
    /// U+040E CYRILLIC CAPITAL LETTER SHORT U
    pub const XK_Byelorussian_SHORTU: KeySym = KeySym(0x06be);
    /// U+040F CYRILLIC CAPITAL LETTER DZHE
    pub const XK_Cyrillic_DZHE: KeySym = KeySym(0x06bf);
    /// U+044E CYRILLIC SMALL LETTER YU
    pub const XK_Cyrillic_yu: KeySym = KeySym(0x06c0);
    /// U+0430 CYRILLIC SMALL LETTER A
    pub const XK_Cyrillic_a: KeySym = KeySym(0x06c1);
    /// U+0431 CYRILLIC SMALL LETTER BE
    pub const XK_Cyrillic_be: KeySym = KeySym(0x06c2);
    /// U+0446 CYRILLIC SMALL LETTER TSE
    pub const XK_Cyrillic_tse: KeySym = KeySym(0x06c3);
    /// U+0434 CYRILLIC SMALL LETTER DE
    pub const XK_Cyrillic_de: KeySym = KeySym(0x06c4);
    /// U+0435 CYRILLIC SMALL LETTER IE
    pub const XK_Cyrillic_ie: KeySym = KeySym(0x06c5);
    /// U+0444 CYRILLIC SMALL LETTER EF
    pub const XK_Cyrillic_ef: KeySym = KeySym(0x06c6);
    /// U+0433 CYRILLIC SMALL LETTER GHE
    pub const XK_Cyrillic_ghe: KeySym = KeySym(0x06c7);
    /// U+0445 CYRILLIC SMALL LETTER HA
    pub const XK_Cyrillic_ha: KeySym = KeySym(0x06c8);
    /// U+0438 CYRILLIC SMALL LETTER I
    pub const XK_Cyrillic_i: KeySym = KeySym(0x06c9);
    /// U+0439 CYRILLIC SMALL LETTER SHORT I
    pub const XK_Cyrillic_shorti: KeySym = KeySym(0x06ca);
    /// U+043A CYRILLIC SMALL LETTER KA
    pub const XK_Cyrillic_ka: KeySym = KeySym(0x06cb);
    /// U+043B CYRILLIC SMALL LETTER EL
    pub const XK_Cyrillic_el: KeySym = KeySym(0x06cc);
    /// U+043C CYRILLIC SMALL LETTER EM
    pub const XK_Cyrillic_em: KeySym = KeySym(0x06cd);
    /// U+043D CYRILLIC SMALL LETTER EN
    pub const XK_Cyrillic_en: KeySym = KeySym(0x06ce);
    /// U+043E CYRILLIC SMALL LETTER O
    pub const XK_Cyrillic_o: KeySym = KeySym(0x06cf);
    /// U+043F CYRILLIC SMALL LETTER PE
    pub const XK_Cyrillic_pe: KeySym = KeySym(0x06d0);
    /// U+044F CYRILLIC SMALL LETTER YA
    pub const XK_Cyrillic_ya: KeySym = KeySym(0x06d1);
    /// U+0440 CYRILLIC SMALL LETTER ER
    pub const XK_Cyrillic_er: KeySym = KeySym(0x06d2);
    /// U+0441 CYRILLIC SMALL LETTER ES
    pub const XK_Cyrillic_es: KeySym = KeySym(0x06d3);
    /// U+0442 CYRILLIC SMALL LETTER TE
    pub const XK_Cyrillic_te: KeySym = KeySym(0x06d4);
    /// U+0443 CYRILLIC SMALL LETTER U
    pub const XK_Cyrillic_u: KeySym = KeySym(0x06d5);
    /// U+0436 CYRILLIC SMALL LETTER ZHE
    pub const XK_Cyrillic_zhe: KeySym = KeySym(0x06d6);
    /// U+0432 CYRILLIC SMALL LETTER VE
    pub const XK_Cyrillic_ve: KeySym = KeySym(0x06d7);
    /// U+044C CYRILLIC SMALL LETTER SOFT SIGN
    pub const XK_Cyrillic_softsign: KeySym = KeySym(0x06d8);
    /// U+044B CYRILLIC SMALL LETTER YERU
    pub const XK_Cyrillic_yeru: KeySym = KeySym(0x06d9);
    /// U+0437 CYRILLIC SMALL LETTER ZE
    pub const XK_Cyrillic_ze: KeySym = KeySym(0x06da);
    /// U+0448 CYRILLIC SMALL LETTER SHA
    pub const XK_Cyrillic_sha: KeySym = KeySym(0x06db);
    /// U+044D CYRILLIC SMALL LETTER E
    pub const XK_Cyrillic_e: KeySym = KeySym(0x06dc);
    /// U+0449 CYRILLIC SMALL LETTER SHCHA
    pub const XK_Cyrillic_shcha: KeySym = KeySym(0x06dd);
    /// U+0447 CYRILLIC SMALL LETTER CHE
    pub const XK_Cyrillic_che: KeySym = KeySym(0x06de);
    /// U+044A CYRILLIC SMALL LETTER HARD SIGN
    pub const XK_Cyrillic_hardsign: KeySym = KeySym(0x06df);
    /// U+042E CYRILLIC CAPITAL LETTER YU
    pub const XK_Cyrillic_YU: KeySym = KeySym(0x06e0);
    /// U+0410 CYRILLIC CAPITAL LETTER A
    pub const XK_Cyrillic_A: KeySym = KeySym(0x06e1);
    /// U+0411 CYRILLIC CAPITAL LETTER BE
    pub const XK_Cyrillic_BE: KeySym = KeySym(0x06e2);
    /// U+0426 CYRILLIC CAPITAL LETTER TSE
    pub const XK_Cyrillic_TSE: KeySym = KeySym(0x06e3);
    /// U+0414 CYRILLIC CAPITAL LETTER DE
    pub const XK_Cyrillic_DE: KeySym = KeySym(0x06e4);
    /// U+0415 CYRILLIC CAPITAL LETTER IE
    pub const XK_Cyrillic_IE: KeySym = KeySym(0x06e5);
    /// U+0424 CYRILLIC CAPITAL LETTER EF
    pub const XK_Cyrillic_EF: KeySym = KeySym(0x06e6);
    /// U+0413 CYRILLIC CAPITAL LETTER GHE
    pub const XK_Cyrillic_GHE: KeySym = KeySym(0x06e7);
    /// U+0425 CYRILLIC CAPITAL LETTER HA
    pub const XK_Cyrillic_HA: KeySym = KeySym(0x06e8);
    /// U+0418 CYRILLIC CAPITAL LETTER I
    pub const XK_Cyrillic_I: KeySym = KeySym(0x06e9);
    /// U+0419 CYRILLIC CAPITAL LETTER SHORT I
    pub const XK_Cyrillic_SHORTI: KeySym = KeySym(0x06ea);
    /// U+041A CYRILLIC CAPITAL LETTER KA
    pub const XK_Cyrillic_KA: KeySym = KeySym(0x06eb);
    /// U+041B CYRILLIC CAPITAL LETTER EL
    pub const XK_Cyrillic_EL: KeySym = KeySym(0x06ec);
    /// U+041C CYRILLIC CAPITAL LETTER EM
    pub const XK_Cyrillic_EM: KeySym = KeySym(0x06ed);
    /// U+041D CYRILLIC CAPITAL LETTER EN
    pub const XK_Cyrillic_EN: KeySym = KeySym(0x06ee);
    /// U+041E CYRILLIC CAPITAL LETTER O
    pub const XK_Cyrillic_O: KeySym = KeySym(0x06ef);
    /// U+041F CYRILLIC CAPITAL LETTER PE
    pub const XK_Cyrillic_PE: KeySym = KeySym(0x06f0);
    /// U+042F CYRILLIC CAPITAL LETTER YA
    pub const XK_Cyrillic_YA: KeySym = KeySym(0x06f1);
    /// U+0420 CYRILLIC CAPITAL LETTER ER
    pub const XK_Cyrillic_ER: KeySym = KeySym(0x06f2);
    /// U+0421 CYRILLIC CAPITAL LETTER ES
    pub const XK_Cyrillic_ES: KeySym = KeySym(0x06f3);
    /// U+0422 CYRILLIC CAPITAL LETTER TE
    pub const XK_Cyrillic_TE: KeySym = KeySym(0x06f4);
    /// U+0423 CYRILLIC CAPITAL LETTER U
    pub const XK_Cyrillic_U: KeySym = KeySym(0x06f5);
    /// U+0416 CYRILLIC CAPITAL LETTER ZHE
    pub const XK_Cyrillic_ZHE: KeySym = KeySym(0x06f6);
    /// U+0412 CYRILLIC CAPITAL LETTER VE
    pub const XK_Cyrillic_VE: KeySym = KeySym(0x06f7);
    /// U+042C CYRILLIC CAPITAL LETTER SOFT SIGN
    pub const XK_Cyrillic_SOFTSIGN: KeySym = KeySym(0x06f8);
    /// U+042B CYRILLIC CAPITAL LETTER YERU
    pub const XK_Cyrillic_YERU: KeySym = KeySym(0x06f9);
    /// U+0417 CYRILLIC CAPITAL LETTER ZE
    pub const XK_Cyrillic_ZE: KeySym = KeySym(0x06fa);
    /// U+0428 CYRILLIC CAPITAL LETTER SHA
    pub const XK_Cyrillic_SHA: KeySym = KeySym(0x06fb);
    /// U+042D CYRILLIC CAPITAL LETTER E
    pub const XK_Cyrillic_E: KeySym = KeySym(0x06fc);
    /// U+0429 CYRILLIC CAPITAL LETTER SHCHA
    pub const XK_Cyrillic_SHCHA: KeySym = KeySym(0x06fd);
    /// U+0427 CYRILLIC CAPITAL LETTER CHE
    pub const XK_Cyrillic_CHE: KeySym = KeySym(0x06fe);
    /// U+042A CYRILLIC CAPITAL LETTER HARD SIGN
    pub const XK_Cyrillic_HARDSIGN: KeySym = KeySym(0x06ff);

    // == Greek == //

    /// U+0386 GREEK CAPITAL LETTER ALPHA WITH TONOS
    pub const XK_Greek_ALPHAaccent: KeySym = KeySym(0x07a1);
    /// U+0388 GREEK CAPITAL LETTER EPSILON WITH TONOS
    pub const XK_Greek_EPSILONaccent: KeySym = KeySym(0x07a2);
    /// U+0389 GREEK CAPITAL LETTER ETA WITH TONOS
    pub const XK_Greek_ETAaccent: KeySym = KeySym(0x07a3);
    /// U+038A GREEK CAPITAL LETTER IOTA WITH TONOS
    pub const XK_Greek_IOTAaccent: KeySym = KeySym(0x07a4);
    /// U+03AA GREEK CAPITAL LETTER IOTA WITH DIALYTIKA
    pub const XK_Greek_IOTAdieresis: KeySym = KeySym(0x07a5);
    /// old typo
    pub const XK_Greek_IOTAdiaeresis: KeySym = KeySym(0x07a5);
    /// U+038C GREEK CAPITAL LETTER OMICRON WITH TONOS
    pub const XK_Greek_OMICRONaccent: KeySym = KeySym(0x07a7);
    /// U+038E GREEK CAPITAL LETTER UPSILON WITH TONOS
    pub const XK_Greek_UPSILONaccent: KeySym = KeySym(0x07a8);
    /// U+03AB GREEK CAPITAL LETTER UPSILON WITH DIALYTIKA
    pub const XK_Greek_UPSILONdieresis: KeySym = KeySym(0x07a9);
    /// U+038F GREEK CAPITAL LETTER OMEGA WITH TONOS
    pub const XK_Greek_OMEGAaccent: KeySym = KeySym(0x07ab);
    /// U+0385 GREEK DIALYTIKA TONOS
    pub const XK_Greek_accentdieresis: KeySym = KeySym(0x07ae);
    /// U+2015 HORIZONTAL BAR
    pub const XK_Greek_horizbar: KeySym = KeySym(0x07af);
    /// U+03AC GREEK SMALL LETTER ALPHA WITH TONOS
    pub const XK_Greek_alphaaccent: KeySym = KeySym(0x07b1);
    /// U+03AD GREEK SMALL LETTER EPSILON WITH TONOS
    pub const XK_Greek_epsilonaccent: KeySym = KeySym(0x07b2);
    /// U+03AE GREEK SMALL LETTER ETA WITH TONOS
    pub const XK_Greek_etaaccent: KeySym = KeySym(0x07b3);
    /// U+03AF GREEK SMALL LETTER IOTA WITH TONOS
    pub const XK_Greek_iotaaccent: KeySym = KeySym(0x07b4);
    /// U+03CA GREEK SMALL LETTER IOTA WITH DIALYTIKA
    pub const XK_Greek_iotadieresis: KeySym = KeySym(0x07b5);
    /// U+0390 GREEK SMALL LETTER IOTA WITH DIALYTIKA AND TONOS
    pub const XK_Greek_iotaaccentdieresis: KeySym = KeySym(0x07b6);
    /// U+03CC GREEK SMALL LETTER OMICRON WITH TONOS
    pub const XK_Greek_omicronaccent: KeySym = KeySym(0x07b7);
    /// U+03CD GREEK SMALL LETTER UPSILON WITH TONOS
    pub const XK_Greek_upsilonaccent: KeySym = KeySym(0x07b8);
    /// U+03CB GREEK SMALL LETTER UPSILON WITH DIALYTIKA
    pub const XK_Greek_upsilondieresis: KeySym = KeySym(0x07b9);
    /// U+03B0 GREEK SMALL LETTER UPSILON WITH DIALYTIKA AND TONOS
    pub const XK_Greek_upsilonaccentdieresis: KeySym = KeySym(0x07ba);
    /// U+03CE GREEK SMALL LETTER OMEGA WITH TONOS
    pub const XK_Greek_omegaaccent: KeySym = KeySym(0x07bb);
    /// U+0391 GREEK CAPITAL LETTER ALPHA
    pub const XK_Greek_ALPHA: KeySym = KeySym(0x07c1);
    /// U+0392 GREEK CAPITAL LETTER BETA
    pub const XK_Greek_BETA: KeySym = KeySym(0x07c2);
    /// U+0393 GREEK CAPITAL LETTER GAMMA
    pub const XK_Greek_GAMMA: KeySym = KeySym(0x07c3);
    /// U+0394 GREEK CAPITAL LETTER DELTA
    pub const XK_Greek_DELTA: KeySym = KeySym(0x07c4);
    /// U+0395 GREEK CAPITAL LETTER EPSILON
    pub const XK_Greek_EPSILON: KeySym = KeySym(0x07c5);
    /// U+0396 GREEK CAPITAL LETTER ZETA
    pub const XK_Greek_ZETA: KeySym = KeySym(0x07c6);
    /// U+0397 GREEK CAPITAL LETTER ETA
    pub const XK_Greek_ETA: KeySym = KeySym(0x07c7);
    /// U+0398 GREEK CAPITAL LETTER THETA
    pub const XK_Greek_THETA: KeySym = KeySym(0x07c8);
    /// U+0399 GREEK CAPITAL LETTER IOTA
    pub const XK_Greek_IOTA: KeySym = KeySym(0x07c9);
    /// U+039A GREEK CAPITAL LETTER KAPPA
    pub const XK_Greek_KAPPA: KeySym = KeySym(0x07ca);
    /// U+039B GREEK CAPITAL LETTER LAMDA
    pub const XK_Greek_LAMBDA: KeySym = KeySym(0x07cb);
    /// U+039C GREEK CAPITAL LETTER MU
    pub const XK_Greek_MU: KeySym = KeySym(0x07cc);
    /// U+039D GREEK CAPITAL LETTER NU
    pub const XK_Greek_NU: KeySym = KeySym(0x07cd);
    /// U+039E GREEK CAPITAL LETTER XI
    pub const XK_Greek_XI: KeySym = KeySym(0x07ce);
    /// U+039F GREEK CAPITAL LETTER OMICRON
    pub const XK_Greek_OMICRON: KeySym = KeySym(0x07cf);
    /// U+03A0 GREEK CAPITAL LETTER PI
    pub const XK_Greek_PI: KeySym = KeySym(0x07d0);
    /// U+03A1 GREEK CAPITAL LETTER RHO
    pub const XK_Greek_RHO: KeySym = KeySym(0x07d1);
    /// U+03A3 GREEK CAPITAL LETTER SIGMA
    pub const XK_Greek_SIGMA: KeySym = KeySym(0x07d2);
    /// U+03A4 GREEK CAPITAL LETTER TAU
    pub const XK_Greek_TAU: KeySym = KeySym(0x07d4);
    /// U+03A5 GREEK CAPITAL LETTER UPSILON
    pub const XK_Greek_UPSILON: KeySym = KeySym(0x07d5);
    /// U+03A6 GREEK CAPITAL LETTER PHI
    pub const XK_Greek_PHI: KeySym = KeySym(0x07d6);
    /// U+03A7 GREEK CAPITAL LETTER CHI
    pub const XK_Greek_CHI: KeySym = KeySym(0x07d7);
    /// U+03A8 GREEK CAPITAL LETTER PSI
    pub const XK_Greek_PSI: KeySym = KeySym(0x07d8);
    /// U+03A9 GREEK CAPITAL LETTER OMEGA
    pub const XK_Greek_OMEGA: KeySym = KeySym(0x07d9);
    /// U+03B1 GREEK SMALL LETTER ALPHA
    pub const XK_Greek_alpha: KeySym = KeySym(0x07e1);
    /// U+03B2 GREEK SMALL LETTER BETA
    pub const XK_Greek_beta: KeySym = KeySym(0x07e2);
    /// U+03B3 GREEK SMALL LETTER GAMMA
    pub const XK_Greek_gamma: KeySym = KeySym(0x07e3);
    /// U+03B4 GREEK SMALL LETTER DELTA
    pub const XK_Greek_delta: KeySym = KeySym(0x07e4);
    /// U+03B5 GREEK SMALL LETTER EPSILON
    pub const XK_Greek_epsilon: KeySym = KeySym(0x07e5);
    /// U+03B6 GREEK SMALL LETTER ZETA
    pub const XK_Greek_zeta: KeySym = KeySym(0x07e6);
    /// U+03B7 GREEK SMALL LETTER ETA
    pub const XK_Greek_eta: KeySym = KeySym(0x07e7);
    /// U+03B8 GREEK SMALL LETTER THETA
    pub const XK_Greek_theta: KeySym = KeySym(0x07e8);
    /// U+03B9 GREEK SMALL LETTER IOTA
    pub const XK_Greek_iota: KeySym = KeySym(0x07e9);
    /// U+03BA GREEK SMALL LETTER KAPPA
    pub const XK_Greek_kappa: KeySym = KeySym(0x07ea);
    /// U+03BB GREEK SMALL LETTER LAMDA
    pub const XK_Greek_lambda: KeySym = KeySym(0x07eb);
    /// U+03BC GREEK SMALL LETTER MU
    pub const XK_Greek_mu: KeySym = KeySym(0x07ec);
    /// U+03BD GREEK SMALL LETTER NU
    pub const XK_Greek_nu: KeySym = KeySym(0x07ed);
    /// U+03BE GREEK SMALL LETTER XI
    pub const XK_Greek_xi: KeySym = KeySym(0x07ee);
    /// U+03BF GREEK SMALL LETTER OMICRON
    pub const XK_Greek_omicron: KeySym = KeySym(0x07ef);
    /// U+03C0 GREEK SMALL LETTER PI
    pub const XK_Greek_pi: KeySym = KeySym(0x07f0);
    /// U+03C1 GREEK SMALL LETTER RHO
    pub const XK_Greek_rho: KeySym = KeySym(0x07f1);
    /// U+03C3 GREEK SMALL LETTER SIGMA
    pub const XK_Greek_sigma: KeySym = KeySym(0x07f2);
    /// U+03C2 GREEK SMALL LETTER FINAL SIGMA
    pub const XK_Greek_finalsmallsigma: KeySym = KeySym(0x07f3);
    /// U+03C4 GREEK SMALL LETTER TAU
    pub const XK_Greek_tau: KeySym = KeySym(0x07f4);
    /// U+03C5 GREEK SMALL LETTER UPSILON
    pub const XK_Greek_upsilon: KeySym = KeySym(0x07f5);
    /// U+03C6 GREEK SMALL LETTER PHI
    pub const XK_Greek_phi: KeySym = KeySym(0x07f6);
    /// U+03C7 GREEK SMALL LETTER CHI
    pub const XK_Greek_chi: KeySym = KeySym(0x07f7);
    /// U+03C8 GREEK SMALL LETTER PSI
    pub const XK_Greek_psi: KeySym = KeySym(0x07f8);
    /// U+03C9 GREEK SMALL LETTER OMEGA
    pub const XK_Greek_omega: KeySym = KeySym(0x07f9);
    /// Alias for XK_Mode_switch
    pub const XK_Greek_switch: KeySym = KeySym(0xff7e);

    // == Technical (from the DEC VT330/VT420 Technical Character Set, http://vt100.net/charsets/technical.html) == //

    /// U+23B7 RADICAL SYMBOL BOTTOM
    pub const XK_leftradical: KeySym = KeySym(0x08a1);
    ///(U+250C BOX DRAWINGS LIGHT DOWN AND RIGHT
    pub const XK_topleftradical: KeySym = KeySym(0x08a2);
    ///(U+2500 BOX DRAWINGS LIGHT HORIZONTAL
    pub const XK_horizconnector: KeySym = KeySym(0x08a3);
    /// U+2320 TOP HALF INTEGRAL
    pub const XK_topintegral: KeySym = KeySym(0x08a4);
    /// U+2321 BOTTOM HALF INTEGRAL
    pub const XK_botintegral: KeySym = KeySym(0x08a5);
    ///(U+2502 BOX DRAWINGS LIGHT VERTICAL
    pub const XK_vertconnector: KeySym = KeySym(0x08a6);
    /// U+23A1 LEFT SQUARE BRACKET UPPER CORNER
    pub const XK_topleftsqbracket: KeySym = KeySym(0x08a7);
    /// U+23A3 LEFT SQUARE BRACKET LOWER CORNER
    pub const XK_botleftsqbracket: KeySym = KeySym(0x08a8);
    /// U+23A4 RIGHT SQUARE BRACKET UPPER CORNER
    pub const XK_toprightsqbracket: KeySym = KeySym(0x08a9);
    /// U+23A6 RIGHT SQUARE BRACKET LOWER CORNER
    pub const XK_botrightsqbracket: KeySym = KeySym(0x08aa);
    /// U+239B LEFT PARENTHESIS UPPER HOOK
    pub const XK_topleftparens: KeySym = KeySym(0x08ab);
    /// U+239D LEFT PARENTHESIS LOWER HOOK
    pub const XK_botleftparens: KeySym = KeySym(0x08ac);
    /// U+239E RIGHT PARENTHESIS UPPER HOOK
    pub const XK_toprightparens: KeySym = KeySym(0x08ad);
    /// U+23A0 RIGHT PARENTHESIS LOWER HOOK
    pub const XK_botrightparens: KeySym = KeySym(0x08ae);
    /// U+23A8 LEFT CURLY BRACKET MIDDLE PIECE
    pub const XK_leftmiddlecurlybrace: KeySym = KeySym(0x08af);
    /// U+23AC RIGHT CURLY BRACKET MIDDLE PIECE
    pub const XK_rightmiddlecurlybrace: KeySym = KeySym(0x08b0);
    pub const XK_topleftsummation: KeySym = KeySym(0x08b1);
    pub const XK_botleftsummation: KeySym = KeySym(0x08b2);
    pub const XK_topvertsummationconnector: KeySym = KeySym(0x08b3);
    pub const XK_botvertsummationconnector: KeySym = KeySym(0x08b4);
    pub const XK_toprightsummation: KeySym = KeySym(0x08b5);
    pub const XK_botrightsummation: KeySym = KeySym(0x08b6);
    pub const XK_rightmiddlesummation: KeySym = KeySym(0x08b7);
    /// U+2264 LESS-THAN OR EQUAL TO
    pub const XK_lessthanequal: KeySym = KeySym(0x08bc);
    /// U+2260 NOT EQUAL TO
    pub const XK_notequal: KeySym = KeySym(0x08bd);
    /// U+2265 GREATER-THAN OR EQUAL TO
    pub const XK_greaterthanequal: KeySym = KeySym(0x08be);
    /// U+222B INTEGRAL
    pub const XK_integral: KeySym = KeySym(0x08bf);
    /// U+2234 THEREFORE
    pub const XK_therefore: KeySym = KeySym(0x08c0);
    /// U+221D PROPORTIONAL TO
    pub const XK_variation: KeySym = KeySym(0x08c1);
    /// U+221E INFINITY
    pub const XK_infinity: KeySym = KeySym(0x08c2);
    /// U+2207 NABLA
    pub const XK_nabla: KeySym = KeySym(0x08c5);
    /// U+223C TILDE OPERATOR
    pub const XK_approximate: KeySym = KeySym(0x08c8);
    /// U+2243 ASYMPTOTICALLY EQUAL TO
    pub const XK_similarequal: KeySym = KeySym(0x08c9);
    /// U+21D4 LEFT RIGHT DOUBLE ARROW
    pub const XK_ifonlyif: KeySym = KeySym(0x08cd);
    /// U+21D2 RIGHTWARDS DOUBLE ARROW
    pub const XK_implies: KeySym = KeySym(0x08ce);
    /// U+2261 IDENTICAL TO
    pub const XK_identical: KeySym = KeySym(0x08cf);
    /// U+221A SQUARE ROOT
    pub const XK_radical: KeySym = KeySym(0x08d6);
    /// U+2282 SUBSET OF
    pub const XK_includedin: KeySym = KeySym(0x08da);
    /// U+2283 SUPERSET OF
    pub const XK_includes: KeySym = KeySym(0x08db);
    /// U+2229 INTERSECTION
    pub const XK_intersection: KeySym = KeySym(0x08dc);
    /// U+222A UNION
    pub const XK_union: KeySym = KeySym(0x08dd);
    /// U+2227 LOGICAL AND
    pub const XK_logicaland: KeySym = KeySym(0x08de);
    /// U+2228 LOGICAL OR
    pub const XK_logicalor: KeySym = KeySym(0x08df);
    /// U+2202 PARTIAL DIFFERENTIAL
    pub const XK_partialderivative: KeySym = KeySym(0x08ef);
    /// U+0192 LATIN SMALL LETTER F WITH HOOK
    pub const XK_function: KeySym = KeySym(0x08f6);
    /// U+2190 LEFTWARDS ARROW
    pub const XK_leftarrow: KeySym = KeySym(0x08fb);
    /// U+2191 UPWARDS ARROW
    pub const XK_uparrow: KeySym = KeySym(0x08fc);
    /// U+2192 RIGHTWARDS ARROW
    pub const XK_rightarrow: KeySym = KeySym(0x08fd);
    /// U+2193 DOWNWARDS ARROW
    pub const XK_downarrow: KeySym = KeySym(0x08fe);

    // == Special == //
    // (from the DEC VT100 Special Graphics Character Set)

    pub const XK_blank: KeySym = KeySym(0x09df);
    /// U+25C6 BLACK DIAMOND
    pub const XK_soliddiamond: KeySym = KeySym(0x09e0);
    /// U+2592 MEDIUM SHADE
    pub const XK_checkerboard: KeySym = KeySym(0x09e1);
    /// U+2409 SYMBOL FOR HORIZONTAL TABULATION
    pub const XK_ht: KeySym = KeySym(0x09e2);
    /// U+240C SYMBOL FOR FORM FEED
    pub const XK_ff: KeySym = KeySym(0x09e3);
    /// U+240D SYMBOL FOR CARRIAGE RETURN
    pub const XK_cr: KeySym = KeySym(0x09e4);
    /// U+240A SYMBOL FOR LINE FEED
    pub const XK_lf: KeySym = KeySym(0x09e5);
    /// U+2424 SYMBOL FOR NEWLINE
    pub const XK_nl: KeySym = KeySym(0x09e8);
    /// U+240B SYMBOL FOR VERTICAL TABULATION
    pub const XK_vt: KeySym = KeySym(0x09e9);
    /// U+2518 BOX DRAWINGS LIGHT UP AND LEFT
    pub const XK_lowrightcorner: KeySym = KeySym(0x09ea);
    /// U+2510 BOX DRAWINGS LIGHT DOWN AND LEFT
    pub const XK_uprightcorner: KeySym = KeySym(0x09eb);
    /// U+250C BOX DRAWINGS LIGHT DOWN AND RIGHT
    pub const XK_upleftcorner: KeySym = KeySym(0x09ec);
    /// U+2514 BOX DRAWINGS LIGHT UP AND RIGHT
    pub const XK_lowleftcorner: KeySym = KeySym(0x09ed);
    /// U+253C BOX DRAWINGS LIGHT VERTICAL AND HORIZONTAL
    pub const XK_crossinglines: KeySym = KeySym(0x09ee);
    /// U+23BA HORIZONTAL SCAN LINE-1
    pub const XK_horizlinescan1: KeySym = KeySym(0x09ef);
    /// U+23BB HORIZONTAL SCAN LINE-3
    pub const XK_horizlinescan3: KeySym = KeySym(0x09f0);
    /// U+2500 BOX DRAWINGS LIGHT HORIZONTAL
    pub const XK_horizlinescan5: KeySym = KeySym(0x09f1);
    /// U+23BC HORIZONTAL SCAN LINE-7
    pub const XK_horizlinescan7: KeySym = KeySym(0x09f2);
    /// U+23BD HORIZONTAL SCAN LINE-9
    pub const XK_horizlinescan9: KeySym = KeySym(0x09f3);
    /// U+251C BOX DRAWINGS LIGHT VERTICAL AND RIGHT
    pub const XK_leftt: KeySym = KeySym(0x09f4);
    /// U+2524 BOX DRAWINGS LIGHT VERTICAL AND LEFT
    pub const XK_rightt: KeySym = KeySym(0x09f5);
    /// U+2534 BOX DRAWINGS LIGHT UP AND HORIZONTAL
    pub const XK_bott: KeySym = KeySym(0x09f6);
    /// U+252C BOX DRAWINGS LIGHT DOWN AND HORIZONTAL
    pub const XK_topt: KeySym = KeySym(0x09f7);
    /// U+2502 BOX DRAWINGS LIGHT VERTICAL
    pub const XK_vertbar: KeySym = KeySym(0x09f8);

    // == Publishing == //
    // (these are probably from a long forgotten DEC Publishing
    // font that once shipped with DECwrite)

    /// U+2003 EM SPACE
    pub const XK_emspace: KeySym = KeySym(0x0aa1);
    /// U+2002 EN SPACE
    pub const XK_enspace: KeySym = KeySym(0x0aa2);
    /// U+2004 THREE-PER-EM SPACE
    pub const XK_em3space: KeySym = KeySym(0x0aa3);
    /// U+2005 FOUR-PER-EM SPACE
    pub const XK_em4space: KeySym = KeySym(0x0aa4);
    /// U+2007 FIGURE SPACE
    pub const XK_digitspace: KeySym = KeySym(0x0aa5);
    /// U+2008 PUNCTUATION SPACE
    pub const XK_punctspace: KeySym = KeySym(0x0aa6);
    /// U+2009 THIN SPACE
    pub const XK_thinspace: KeySym = KeySym(0x0aa7);
    /// U+200A HAIR SPACE
    pub const XK_hairspace: KeySym = KeySym(0x0aa8);
    /// U+2014 EM DASH
    pub const XK_emdash: KeySym = KeySym(0x0aa9);
    /// U+2013 EN DASH
    pub const XK_endash: KeySym = KeySym(0x0aaa);
    ///(U+2423 OPEN BOX
    pub const XK_signifblank: KeySym = KeySym(0x0aac);
    /// U+2026 HORIZONTAL ELLIPSIS
    pub const XK_ellipsis: KeySym = KeySym(0x0aae);
    /// U+2025 TWO DOT LEADER
    pub const XK_doubbaselinedot: KeySym = KeySym(0x0aaf);
    /// U+2153 VULGAR FRACTION ONE THIRD
    pub const XK_onethird: KeySym = KeySym(0x0ab0);
    /// U+2154 VULGAR FRACTION TWO THIRDS
    pub const XK_twothirds: KeySym = KeySym(0x0ab1);
    /// U+2155 VULGAR FRACTION ONE FIFTH
    pub const XK_onefifth: KeySym = KeySym(0x0ab2);
    /// U+2156 VULGAR FRACTION TWO FIFTHS
    pub const XK_twofifths: KeySym = KeySym(0x0ab3);
    /// U+2157 VULGAR FRACTION THREE FIFTHS
    pub const XK_threefifths: KeySym = KeySym(0x0ab4);
    /// U+2158 VULGAR FRACTION FOUR FIFTHS
    pub const XK_fourfifths: KeySym = KeySym(0x0ab5);
    /// U+2159 VULGAR FRACTION ONE SIXTH
    pub const XK_onesixth: KeySym = KeySym(0x0ab6);
    /// U+215A VULGAR FRACTION FIVE SIXTHS
    pub const XK_fivesixths: KeySym = KeySym(0x0ab7);
    /// U+2105 CARE OF
    pub const XK_careof: KeySym = KeySym(0x0ab8);
    /// U+2012 FIGURE DASH
    pub const XK_figdash: KeySym = KeySym(0x0abb);
    ///(U+2329 LEFT-POINTING ANGLE BRACKET
    pub const XK_leftanglebracket: KeySym = KeySym(0x0abc);
    ///(U+002E FULL STOP
    pub const XK_decimalpoint: KeySym = KeySym(0x0abd);
    ///(U+232A RIGHT-POINTING ANGLE BRACKET
    pub const XK_rightanglebracket: KeySym = KeySym(0x0abe);
    pub const XK_marker: KeySym = KeySym(0x0abf);
    /// U+215B VULGAR FRACTION ONE EIGHTH
    pub const XK_oneeighth: KeySym = KeySym(0x0ac3);
    /// U+215C VULGAR FRACTION THREE EIGHTHS
    pub const XK_threeeighths: KeySym = KeySym(0x0ac4);
    /// U+215D VULGAR FRACTION FIVE EIGHTHS
    pub const XK_fiveeighths: KeySym = KeySym(0x0ac5);
    /// U+215E VULGAR FRACTION SEVEN EIGHTHS
    pub const XK_seveneighths: KeySym = KeySym(0x0ac6);
    /// U+2122 TRADE MARK SIGN
    pub const XK_trademark: KeySym = KeySym(0x0ac9);
    ///(U+2613 SALTIRE
    pub const XK_signaturemark: KeySym = KeySym(0x0aca);
    pub const XK_trademarkincircle: KeySym = KeySym(0x0acb);
    ///(U+25C1 WHITE LEFT-POINTING TRIANGLE
    pub const XK_leftopentriangle: KeySym = KeySym(0x0acc);
    ///(U+25B7 WHITE RIGHT-POINTING TRIANGLE
    pub const XK_rightopentriangle: KeySym = KeySym(0x0acd);
    ///(U+25CB WHITE CIRCLE
    pub const XK_emopencircle: KeySym = KeySym(0x0ace);
    ///(U+25AF WHITE VERTICAL RECTANGLE
    pub const XK_emopenrectangle: KeySym = KeySym(0x0acf);
    /// U+2018 LEFT SINGLE QUOTATION MARK
    pub const XK_leftsinglequotemark: KeySym = KeySym(0x0ad0);
    /// U+2019 RIGHT SINGLE QUOTATION MARK
    pub const XK_rightsinglequotemark: KeySym = KeySym(0x0ad1);
    /// U+201C LEFT DOUBLE QUOTATION MARK
    pub const XK_leftdoublequotemark: KeySym = KeySym(0x0ad2);
    /// U+201D RIGHT DOUBLE QUOTATION MARK
    pub const XK_rightdoublequotemark: KeySym = KeySym(0x0ad3);
    /// U+211E PRESCRIPTION TAKE
    pub const XK_prescription: KeySym = KeySym(0x0ad4);
    /// U+2030 PER MILLE SIGN
    pub const XK_permille: KeySym = KeySym(0x0ad5);
    /// U+2032 PRIME
    pub const XK_minutes: KeySym = KeySym(0x0ad6);
    /// U+2033 DOUBLE PRIME
    pub const XK_seconds: KeySym = KeySym(0x0ad7);
    /// U+271D LATIN CROSS
    pub const XK_latincross: KeySym = KeySym(0x0ad9);
    pub const XK_hexagram: KeySym = KeySym(0x0ada);
    ///(U+25AC BLACK RECTANGLE
    pub const XK_filledrectbullet: KeySym = KeySym(0x0adb);
    ///(U+25C0 BLACK LEFT-POINTING TRIANGLE
    pub const XK_filledlefttribullet: KeySym = KeySym(0x0adc);
    ///(U+25B6 BLACK RIGHT-POINTING TRIANGLE
    pub const XK_filledrighttribullet: KeySym = KeySym(0x0add);
    ///(U+25CF BLACK CIRCLE
    pub const XK_emfilledcircle: KeySym = KeySym(0x0ade);
    ///(U+25AE BLACK VERTICAL RECTANGLE
    pub const XK_emfilledrect: KeySym = KeySym(0x0adf);
    ///(U+25E6 WHITE BULLET
    pub const XK_enopencircbullet: KeySym = KeySym(0x0ae0);
    ///(U+25AB WHITE SMALL SQUARE
    pub const XK_enopensquarebullet: KeySym = KeySym(0x0ae1);
    ///(U+25AD WHITE RECTANGLE
    pub const XK_openrectbullet: KeySym = KeySym(0x0ae2);
    ///(U+25B3 WHITE UP-POINTING TRIANGLE
    pub const XK_opentribulletup: KeySym = KeySym(0x0ae3);
    ///(U+25BD WHITE DOWN-POINTING TRIANGLE
    pub const XK_opentribulletdown: KeySym = KeySym(0x0ae4);
    ///(U+2606 WHITE STAR
    pub const XK_openstar: KeySym = KeySym(0x0ae5);
    ///(U+2022 BULLET
    pub const XK_enfilledcircbullet: KeySym = KeySym(0x0ae6);
    ///(U+25AA BLACK SMALL SQUARE
    pub const XK_enfilledsqbullet: KeySym = KeySym(0x0ae7);
    ///(U+25B2 BLACK UP-POINTING TRIANGLE
    pub const XK_filledtribulletup: KeySym = KeySym(0x0ae8);
    ///(U+25BC BLACK DOWN-POINTING TRIANGLE
    pub const XK_filledtribulletdown: KeySym = KeySym(0x0ae9);
    ///(U+261C WHITE LEFT POINTING INDEX
    pub const XK_leftpointer: KeySym = KeySym(0x0aea);
    ///(U+261E WHITE RIGHT POINTING INDEX
    pub const XK_rightpointer: KeySym = KeySym(0x0aeb);
    /// U+2663 BLACK CLUB SUIT
    pub const XK_club: KeySym = KeySym(0x0aec);
    /// U+2666 BLACK DIAMOND SUIT
    pub const XK_diamond: KeySym = KeySym(0x0aed);
    /// U+2665 BLACK HEART SUIT
    pub const XK_heart: KeySym = KeySym(0x0aee);
    /// U+2720 MALTESE CROSS
    pub const XK_maltesecross: KeySym = KeySym(0x0af0);
    /// U+2020 DAGGER
    pub const XK_dagger: KeySym = KeySym(0x0af1);
    /// U+2021 DOUBLE DAGGER
    pub const XK_doubledagger: KeySym = KeySym(0x0af2);
    /// U+2713 CHECK MARK
    pub const XK_checkmark: KeySym = KeySym(0x0af3);
    /// U+2717 BALLOT X
    pub const XK_ballotcross: KeySym = KeySym(0x0af4);
    /// U+266F MUSIC SHARP SIGN
    pub const XK_musicalsharp: KeySym = KeySym(0x0af5);
    /// U+266D MUSIC FLAT SIGN
    pub const XK_musicalflat: KeySym = KeySym(0x0af6);
    /// U+2642 MALE SIGN
    pub const XK_malesymbol: KeySym = KeySym(0x0af7);
    /// U+2640 FEMALE SIGN
    pub const XK_femalesymbol: KeySym = KeySym(0x0af8);
    /// U+260E BLACK TELEPHONE
    pub const XK_telephone: KeySym = KeySym(0x0af9);
    /// U+2315 TELEPHONE RECORDER
    pub const XK_telephonerecorder: KeySym = KeySym(0x0afa);
    /// U+2117 SOUND RECORDING COPYRIGHT
    pub const XK_phonographcopyright: KeySym = KeySym(0x0afb);
    /// U+2038 CARET
    pub const XK_caret: KeySym = KeySym(0x0afc);
    /// U+201A SINGLE LOW-9 QUOTATION MARK
    pub const XK_singlelowquotemark: KeySym = KeySym(0x0afd);
    /// U+201E DOUBLE LOW-9 QUOTATION MARK
    pub const XK_doublelowquotemark: KeySym = KeySym(0x0afe);
    pub const XK_cursor: KeySym = KeySym(0x0aff);

    // == APL == //

    ///(U+003C LESS-THAN SIGN
    pub const XK_leftcaret: KeySym = KeySym(0x0ba3);
    ///(U+003E GREATER-THAN SIGN
    pub const XK_rightcaret: KeySym = KeySym(0x0ba6);
    ///(U+2228 LOGICAL OR
    pub const XK_downcaret: KeySym = KeySym(0x0ba8);
    ///(U+2227 LOGICAL AND
    pub const XK_upcaret: KeySym = KeySym(0x0ba9);
    ///(U+00AF MACRON
    pub const XK_overbar: KeySym = KeySym(0x0bc0);
    /// U+22A4 DOWN TACK
    pub const XK_downtack: KeySym = KeySym(0x0bc2);
    ///(U+2229 INTERSECTION
    pub const XK_upshoe: KeySym = KeySym(0x0bc3);
    /// U+230A LEFT FLOOR
    pub const XK_downstile: KeySym = KeySym(0x0bc4);
    ///(U+005F LOW LINE
    pub const XK_underbar: KeySym = KeySym(0x0bc6);
    /// U+2218 RING OPERATOR
    pub const XK_jot: KeySym = KeySym(0x0bca);
    /// U+2395 APL FUNCTIONAL SYMBOL QUAD
    pub const XK_quad: KeySym = KeySym(0x0bcc);
    /// U+22A5 UP TACK
    pub const XK_uptack: KeySym = KeySym(0x0bce);
    /// U+25CB WHITE CIRCLE
    pub const XK_circle: KeySym = KeySym(0x0bcf);
    /// U+2308 LEFT CEILING
    pub const XK_upstile: KeySym = KeySym(0x0bd3);
    ///(U+222A UNION
    pub const XK_downshoe: KeySym = KeySym(0x0bd6);
    ///(U+2283 SUPERSET OF
    pub const XK_rightshoe: KeySym = KeySym(0x0bd8);
    ///(U+2282 SUBSET OF
    pub const XK_leftshoe: KeySym = KeySym(0x0bda);
    /// U+22A3 LEFT TACK
    pub const XK_lefttack: KeySym = KeySym(0x0bdc);
    /// U+22A2 RIGHT TACK
    pub const XK_righttack: KeySym = KeySym(0x0bfc);

    // == Hebrew == //

    /// U+2017 DOUBLE LOW LINE
    pub const XK_hebrew_doublelowline: KeySym = KeySym(0x0cdf);
    /// U+05D0 HEBREW LETTER ALEF
    pub const XK_hebrew_aleph: KeySym = KeySym(0x0ce0);
    /// U+05D1 HEBREW LETTER BET
    pub const XK_hebrew_bet: KeySym = KeySym(0x0ce1);
    /// U+05D2 HEBREW LETTER GIMEL
    pub const XK_hebrew_gimel: KeySym = KeySym(0x0ce2);
    /// U+05D3 HEBREW LETTER DALET
    pub const XK_hebrew_dalet: KeySym = KeySym(0x0ce3);
    /// U+05D4 HEBREW LETTER HE
    pub const XK_hebrew_he: KeySym = KeySym(0x0ce4);
    /// U+05D5 HEBREW LETTER VAV
    pub const XK_hebrew_waw: KeySym = KeySym(0x0ce5);
    /// U+05D6 HEBREW LETTER ZAYIN
    pub const XK_hebrew_zain: KeySym = KeySym(0x0ce6);
    /// U+05D7 HEBREW LETTER HET
    pub const XK_hebrew_chet: KeySym = KeySym(0x0ce7);
    /// U+05D8 HEBREW LETTER TET
    pub const XK_hebrew_tet: KeySym = KeySym(0x0ce8);
    /// U+05D9 HEBREW LETTER YOD
    pub const XK_hebrew_yod: KeySym = KeySym(0x0ce9);
    /// U+05DA HEBREW LETTER FINAL KAF
    pub const XK_hebrew_finalkaph: KeySym = KeySym(0x0cea);
    /// U+05DB HEBREW LETTER KAF
    pub const XK_hebrew_kaph: KeySym = KeySym(0x0ceb);
    /// U+05DC HEBREW LETTER LAMED
    pub const XK_hebrew_lamed: KeySym = KeySym(0x0cec);
    /// U+05DD HEBREW LETTER FINAL MEM
    pub const XK_hebrew_finalmem: KeySym = KeySym(0x0ced);
    /// U+05DE HEBREW LETTER MEM
    pub const XK_hebrew_mem: KeySym = KeySym(0x0cee);
    /// U+05DF HEBREW LETTER FINAL NUN
    pub const XK_hebrew_finalnun: KeySym = KeySym(0x0cef);
    /// U+05E0 HEBREW LETTER NUN
    pub const XK_hebrew_nun: KeySym = KeySym(0x0cf0);
    /// U+05E1 HEBREW LETTER SAMEKH
    pub const XK_hebrew_samech: KeySym = KeySym(0x0cf1);
    /// U+05E2 HEBREW LETTER AYIN
    pub const XK_hebrew_ayin: KeySym = KeySym(0x0cf2);
    /// U+05E3 HEBREW LETTER FINAL PE
    pub const XK_hebrew_finalpe: KeySym = KeySym(0x0cf3);
    /// U+05E4 HEBREW LETTER PE
    pub const XK_hebrew_pe: KeySym = KeySym(0x0cf4);
    /// U+05E5 HEBREW LETTER FINAL TSADI
    pub const XK_hebrew_finalzade: KeySym = KeySym(0x0cf5);
    /// U+05E6 HEBREW LETTER TSADI
    pub const XK_hebrew_zade: KeySym = KeySym(0x0cf6);
    /// U+05E7 HEBREW LETTER QOF
    pub const XK_hebrew_qoph: KeySym = KeySym(0x0cf7);
    /// U+05E8 HEBREW LETTER RESH
    pub const XK_hebrew_resh: KeySym = KeySym(0x0cf8);
    /// U+05E9 HEBREW LETTER SHIN
    pub const XK_hebrew_shin: KeySym = KeySym(0x0cf9);
    /// U+05EA HEBREW LETTER TAV
    pub const XK_hebrew_taw: KeySym = KeySym(0x0cfa);
    /// Alias for XK_Mode_switch
    pub const XK_Hebrew_switch: KeySym = KeySym(0xff7e);

    // == Thai == //

    /// U+0E01 THAI CHARACTER KO KAI
    pub const XK_Thai_kokai: KeySym = KeySym(0x0da1);
    /// U+0E02 THAI CHARACTER KHO KHAI
    pub const XK_Thai_khokhai: KeySym = KeySym(0x0da2);
    /// U+0E03 THAI CHARACTER KHO KHUAT
    pub const XK_Thai_khokhuat: KeySym = KeySym(0x0da3);
    /// U+0E04 THAI CHARACTER KHO KHWAI
    pub const XK_Thai_khokhwai: KeySym = KeySym(0x0da4);
    /// U+0E05 THAI CHARACTER KHO KHON
    pub const XK_Thai_khokhon: KeySym = KeySym(0x0da5);
    /// U+0E06 THAI CHARACTER KHO RAKHANG
    pub const XK_Thai_khorakhang: KeySym = KeySym(0x0da6);
    /// U+0E07 THAI CHARACTER NGO NGU
    pub const XK_Thai_ngongu: KeySym = KeySym(0x0da7);
    /// U+0E08 THAI CHARACTER CHO CHAN
    pub const XK_Thai_chochan: KeySym = KeySym(0x0da8);
    /// U+0E09 THAI CHARACTER CHO CHING
    pub const XK_Thai_choching: KeySym = KeySym(0x0da9);
    /// U+0E0A THAI CHARACTER CHO CHANG
    pub const XK_Thai_chochang: KeySym = KeySym(0x0daa);
    /// U+0E0B THAI CHARACTER SO SO
    pub const XK_Thai_soso: KeySym = KeySym(0x0dab);
    /// U+0E0C THAI CHARACTER CHO CHOE
    pub const XK_Thai_chochoe: KeySym = KeySym(0x0dac);
    /// U+0E0D THAI CHARACTER YO YING
    pub const XK_Thai_yoying: KeySym = KeySym(0x0dad);
    /// U+0E0E THAI CHARACTER DO CHADA
    pub const XK_Thai_dochada: KeySym = KeySym(0x0dae);
    /// U+0E0F THAI CHARACTER TO PATAK
    pub const XK_Thai_topatak: KeySym = KeySym(0x0daf);
    /// U+0E10 THAI CHARACTER THO THAN
    pub const XK_Thai_thothan: KeySym = KeySym(0x0db0);
    /// U+0E11 THAI CHARACTER THO NANGMONTHO
    pub const XK_Thai_thonangmontho: KeySym = KeySym(0x0db1);
    /// U+0E12 THAI CHARACTER THO PHUTHAO
    pub const XK_Thai_thophuthao: KeySym = KeySym(0x0db2);
    /// U+0E13 THAI CHARACTER NO NEN
    pub const XK_Thai_nonen: KeySym = KeySym(0x0db3);
    /// U+0E14 THAI CHARACTER DO DEK
    pub const XK_Thai_dodek: KeySym = KeySym(0x0db4);
    /// U+0E15 THAI CHARACTER TO TAO
    pub const XK_Thai_totao: KeySym = KeySym(0x0db5);
    /// U+0E16 THAI CHARACTER THO THUNG
    pub const XK_Thai_thothung: KeySym = KeySym(0x0db6);
    /// U+0E17 THAI CHARACTER THO THAHAN
    pub const XK_Thai_thothahan: KeySym = KeySym(0x0db7);
    /// U+0E18 THAI CHARACTER THO THONG
    pub const XK_Thai_thothong: KeySym = KeySym(0x0db8);
    /// U+0E19 THAI CHARACTER NO NU
    pub const XK_Thai_nonu: KeySym = KeySym(0x0db9);
    /// U+0E1A THAI CHARACTER BO BAIMAI
    pub const XK_Thai_bobaimai: KeySym = KeySym(0x0dba);
    /// U+0E1B THAI CHARACTER PO PLA
    pub const XK_Thai_popla: KeySym = KeySym(0x0dbb);
    /// U+0E1C THAI CHARACTER PHO PHUNG
    pub const XK_Thai_phophung: KeySym = KeySym(0x0dbc);
    /// U+0E1D THAI CHARACTER FO FA
    pub const XK_Thai_fofa: KeySym = KeySym(0x0dbd);
    /// U+0E1E THAI CHARACTER PHO PHAN
    pub const XK_Thai_phophan: KeySym = KeySym(0x0dbe);
    /// U+0E1F THAI CHARACTER FO FAN
    pub const XK_Thai_fofan: KeySym = KeySym(0x0dbf);
    /// U+0E20 THAI CHARACTER PHO SAMPHAO
    pub const XK_Thai_phosamphao: KeySym = KeySym(0x0dc0);
    /// U+0E21 THAI CHARACTER MO MA
    pub const XK_Thai_moma: KeySym = KeySym(0x0dc1);
    /// U+0E22 THAI CHARACTER YO YAK
    pub const XK_Thai_yoyak: KeySym = KeySym(0x0dc2);
    /// U+0E23 THAI CHARACTER RO RUA
    pub const XK_Thai_rorua: KeySym = KeySym(0x0dc3);
    /// U+0E24 THAI CHARACTER RU
    pub const XK_Thai_ru: KeySym = KeySym(0x0dc4);
    /// U+0E25 THAI CHARACTER LO LING
    pub const XK_Thai_loling: KeySym = KeySym(0x0dc5);
    /// U+0E26 THAI CHARACTER LU
    pub const XK_Thai_lu: KeySym = KeySym(0x0dc6);
    /// U+0E27 THAI CHARACTER WO WAEN
    pub const XK_Thai_wowaen: KeySym = KeySym(0x0dc7);
    /// U+0E28 THAI CHARACTER SO SALA
    pub const XK_Thai_sosala: KeySym = KeySym(0x0dc8);
    /// U+0E29 THAI CHARACTER SO RUSI
    pub const XK_Thai_sorusi: KeySym = KeySym(0x0dc9);
    /// U+0E2A THAI CHARACTER SO SUA
    pub const XK_Thai_sosua: KeySym = KeySym(0x0dca);
    /// U+0E2B THAI CHARACTER HO HIP
    pub const XK_Thai_hohip: KeySym = KeySym(0x0dcb);
    /// U+0E2C THAI CHARACTER LO CHULA
    pub const XK_Thai_lochula: KeySym = KeySym(0x0dcc);
    /// U+0E2D THAI CHARACTER O ANG
    pub const XK_Thai_oang: KeySym = KeySym(0x0dcd);
    /// U+0E2E THAI CHARACTER HO NOKHUK
    pub const XK_Thai_honokhuk: KeySym = KeySym(0x0dce);
    /// U+0E2F THAI CHARACTER PAIYANNOI
    pub const XK_Thai_paiyannoi: KeySym = KeySym(0x0dcf);
    /// U+0E30 THAI CHARACTER SARA A
    pub const XK_Thai_saraa: KeySym = KeySym(0x0dd0);
    /// U+0E31 THAI CHARACTER MAI HAN-AKAT
    pub const XK_Thai_maihanakat: KeySym = KeySym(0x0dd1);
    /// U+0E32 THAI CHARACTER SARA AA
    pub const XK_Thai_saraaa: KeySym = KeySym(0x0dd2);
    /// U+0E33 THAI CHARACTER SARA AM
    pub const XK_Thai_saraam: KeySym = KeySym(0x0dd3);
    /// U+0E34 THAI CHARACTER SARA I
    pub const XK_Thai_sarai: KeySym = KeySym(0x0dd4);
    /// U+0E35 THAI CHARACTER SARA II
    pub const XK_Thai_saraii: KeySym = KeySym(0x0dd5);
    /// U+0E36 THAI CHARACTER SARA UE
    pub const XK_Thai_saraue: KeySym = KeySym(0x0dd6);
    /// U+0E37 THAI CHARACTER SARA UEE
    pub const XK_Thai_sarauee: KeySym = KeySym(0x0dd7);
    /// U+0E38 THAI CHARACTER SARA U
    pub const XK_Thai_sarau: KeySym = KeySym(0x0dd8);
    /// U+0E39 THAI CHARACTER SARA UU
    pub const XK_Thai_sarauu: KeySym = KeySym(0x0dd9);
    /// U+0E3A THAI CHARACTER PHINTHU
    pub const XK_Thai_phinthu: KeySym = KeySym(0x0dda);
    pub const XK_Thai_maihanakat_maitho: KeySym = KeySym(0x0dde);
    /// U+0E3F THAI CURRENCY SYMBOL BAHT
    pub const XK_Thai_baht: KeySym = KeySym(0x0ddf);
    /// U+0E40 THAI CHARACTER SARA E
    pub const XK_Thai_sarae: KeySym = KeySym(0x0de0);
    /// U+0E41 THAI CHARACTER SARA AE
    pub const XK_Thai_saraae: KeySym = KeySym(0x0de1);
    /// U+0E42 THAI CHARACTER SARA O
    pub const XK_Thai_sarao: KeySym = KeySym(0x0de2);
    /// U+0E43 THAI CHARACTER SARA AI MAIMUAN
    pub const XK_Thai_saraaimaimuan: KeySym = KeySym(0x0de3);
    /// U+0E44 THAI CHARACTER SARA AI MAIMALAI
    pub const XK_Thai_saraaimaimalai: KeySym = KeySym(0x0de4);
    /// U+0E45 THAI CHARACTER LAKKHANGYAO
    pub const XK_Thai_lakkhangyao: KeySym = KeySym(0x0de5);
    /// U+0E46 THAI CHARACTER MAIYAMOK
    pub const XK_Thai_maiyamok: KeySym = KeySym(0x0de6);
    /// U+0E47 THAI CHARACTER MAITAIKHU
    pub const XK_Thai_maitaikhu: KeySym = KeySym(0x0de7);
    /// U+0E48 THAI CHARACTER MAI EK
    pub const XK_Thai_maiek: KeySym = KeySym(0x0de8);
    /// U+0E49 THAI CHARACTER MAI THO
    pub const XK_Thai_maitho: KeySym = KeySym(0x0de9);
    /// U+0E4A THAI CHARACTER MAI TRI
    pub const XK_Thai_maitri: KeySym = KeySym(0x0dea);
    /// U+0E4B THAI CHARACTER MAI CHATTAWA
    pub const XK_Thai_maichattawa: KeySym = KeySym(0x0deb);
    /// U+0E4C THAI CHARACTER THANTHAKHAT
    pub const XK_Thai_thanthakhat: KeySym = KeySym(0x0dec);
    /// U+0E4D THAI CHARACTER NIKHAHIT
    pub const XK_Thai_nikhahit: KeySym = KeySym(0x0ded);
    /// U+0E50 THAI DIGIT ZERO
    pub const XK_Thai_leksun: KeySym = KeySym(0x0df0);
    /// U+0E51 THAI DIGIT ONE
    pub const XK_Thai_leknung: KeySym = KeySym(0x0df1);
    /// U+0E52 THAI DIGIT TWO
    pub const XK_Thai_leksong: KeySym = KeySym(0x0df2);
    /// U+0E53 THAI DIGIT THREE
    pub const XK_Thai_leksam: KeySym = KeySym(0x0df3);
    /// U+0E54 THAI DIGIT FOUR
    pub const XK_Thai_leksi: KeySym = KeySym(0x0df4);
    /// U+0E55 THAI DIGIT FIVE
    pub const XK_Thai_lekha: KeySym = KeySym(0x0df5);
    /// U+0E56 THAI DIGIT SIX
    pub const XK_Thai_lekhok: KeySym = KeySym(0x0df6);
    /// U+0E57 THAI DIGIT SEVEN
    pub const XK_Thai_lekchet: KeySym = KeySym(0x0df7);
    /// U+0E58 THAI DIGIT EIGHT
    pub const XK_Thai_lekpaet: KeySym = KeySym(0x0df8);
    /// U+0E59 THAI DIGIT NINE
    pub const XK_Thai_lekkao: KeySym = KeySym(0x0df9);

    // == Korean == //

    /// Hangul start/stop(toggle)
    pub const XK_Hangul: KeySym = KeySym(0xff31);
    /// Hangul start
    pub const XK_Hangul_Start: KeySym = KeySym(0xff32);
    /// Hangul end, English start
    pub const XK_Hangul_End: KeySym = KeySym(0xff33);
    /// Start Hangul->Hanja Conversion
    pub const XK_Hangul_Hanja: KeySym = KeySym(0xff34);
    /// Hangul Jamo mode
    pub const XK_Hangul_Jamo: KeySym = KeySym(0xff35);
    /// Hangul Romaja mode
    pub const XK_Hangul_Romaja: KeySym = KeySym(0xff36);
    /// Hangul code input mode
    pub const XK_Hangul_Codeinput: KeySym = KeySym(0xff37);
    /// Jeonja mode
    pub const XK_Hangul_Jeonja: KeySym = KeySym(0xff38);
    /// Banja mode
    pub const XK_Hangul_Banja: KeySym = KeySym(0xff39);
    /// Pre Hanja conversion
    pub const XK_Hangul_PreHanja: KeySym = KeySym(0xff3a);
    /// Post Hanja conversion
    pub const XK_Hangul_PostHanja: KeySym = KeySym(0xff3b);
    /// Single candidate
    pub const XK_Hangul_SingleCandidate: KeySym = KeySym(0xff3c);
    /// Multiple candidate
    pub const XK_Hangul_MultipleCandidate: KeySym = KeySym(0xff3d);
    /// Previous candidate
    pub const XK_Hangul_PreviousCandidate: KeySym = KeySym(0xff3e);
    /// Special symbols
    pub const XK_Hangul_Special: KeySym = KeySym(0xff3f);
    /// Alias for XK_Mode_switch
    pub const XK_Hangul_switch: KeySym = KeySym(0xff7e);

    // Hangul Consonant Characters

    /// U+3131 HANGUL LETTER KIYEOK
    pub const XK_Hangul_Kiyeog: KeySym = KeySym(0x0ea1);
    /// U+3132 HANGUL LETTER SSANGKIYEOK
    pub const XK_Hangul_SsangKiyeog: KeySym = KeySym(0x0ea2);
    /// U+3133 HANGUL LETTER KIYEOK-SIOS
    pub const XK_Hangul_KiyeogSios: KeySym = KeySym(0x0ea3);
    /// U+3134 HANGUL LETTER NIEUN
    pub const XK_Hangul_Nieun: KeySym = KeySym(0x0ea4);
    /// U+3135 HANGUL LETTER NIEUN-CIEUC
    pub const XK_Hangul_NieunJieuj: KeySym = KeySym(0x0ea5);
    /// U+3136 HANGUL LETTER NIEUN-HIEUH
    pub const XK_Hangul_NieunHieuh: KeySym = KeySym(0x0ea6);
    /// U+3137 HANGUL LETTER TIKEUT
    pub const XK_Hangul_Dikeud: KeySym = KeySym(0x0ea7);
    /// U+3138 HANGUL LETTER SSANGTIKEUT
    pub const XK_Hangul_SsangDikeud: KeySym = KeySym(0x0ea8);
    /// U+3139 HANGUL LETTER RIEUL
    pub const XK_Hangul_Rieul: KeySym = KeySym(0x0ea9);
    /// U+313A HANGUL LETTER RIEUL-KIYEOK
    pub const XK_Hangul_RieulKiyeog: KeySym = KeySym(0x0eaa);
    /// U+313B HANGUL LETTER RIEUL-MIEUM
    pub const XK_Hangul_RieulMieum: KeySym = KeySym(0x0eab);
    /// U+313C HANGUL LETTER RIEUL-PIEUP
    pub const XK_Hangul_RieulPieub: KeySym = KeySym(0x0eac);
    /// U+313D HANGUL LETTER RIEUL-SIOS
    pub const XK_Hangul_RieulSios: KeySym = KeySym(0x0ead);
    /// U+313E HANGUL LETTER RIEUL-THIEUTH
    pub const XK_Hangul_RieulTieut: KeySym = KeySym(0x0eae);
    /// U+313F HANGUL LETTER RIEUL-PHIEUPH
    pub const XK_Hangul_RieulPhieuf: KeySym = KeySym(0x0eaf);
    /// U+3140 HANGUL LETTER RIEUL-HIEUH
    pub const XK_Hangul_RieulHieuh: KeySym = KeySym(0x0eb0);
    /// U+3141 HANGUL LETTER MIEUM
    pub const XK_Hangul_Mieum: KeySym = KeySym(0x0eb1);
    /// U+3142 HANGUL LETTER PIEUP
    pub const XK_Hangul_Pieub: KeySym = KeySym(0x0eb2);
    /// U+3143 HANGUL LETTER SSANGPIEUP
    pub const XK_Hangul_SsangPieub: KeySym = KeySym(0x0eb3);
    /// U+3144 HANGUL LETTER PIEUP-SIOS
    pub const XK_Hangul_PieubSios: KeySym = KeySym(0x0eb4);
    /// U+3145 HANGUL LETTER SIOS
    pub const XK_Hangul_Sios: KeySym = KeySym(0x0eb5);
    /// U+3146 HANGUL LETTER SSANGSIOS
    pub const XK_Hangul_SsangSios: KeySym = KeySym(0x0eb6);
    /// U+3147 HANGUL LETTER IEUNG
    pub const XK_Hangul_Ieung: KeySym = KeySym(0x0eb7);
    /// U+3148 HANGUL LETTER CIEUC
    pub const XK_Hangul_Jieuj: KeySym = KeySym(0x0eb8);
    /// U+3149 HANGUL LETTER SSANGCIEUC
    pub const XK_Hangul_SsangJieuj: KeySym = KeySym(0x0eb9);
    /// U+314A HANGUL LETTER CHIEUCH
    pub const XK_Hangul_Cieuc: KeySym = KeySym(0x0eba);
    /// U+314B HANGUL LETTER KHIEUKH
    pub const XK_Hangul_Khieuq: KeySym = KeySym(0x0ebb);
    /// U+314C HANGUL LETTER THIEUTH
    pub const XK_Hangul_Tieut: KeySym = KeySym(0x0ebc);
    /// U+314D HANGUL LETTER PHIEUPH
    pub const XK_Hangul_Phieuf: KeySym = KeySym(0x0ebd);
    /// U+314E HANGUL LETTER HIEUH
    pub const XK_Hangul_Hieuh: KeySym = KeySym(0x0ebe);

    // Hangul Vowel Characters

    /// U+314F HANGUL LETTER A
    pub const XK_Hangul_A: KeySym = KeySym(0x0ebf);
    /// U+3150 HANGUL LETTER AE
    pub const XK_Hangul_AE: KeySym = KeySym(0x0ec0);
    /// U+3151 HANGUL LETTER YA
    pub const XK_Hangul_YA: KeySym = KeySym(0x0ec1);
    /// U+3152 HANGUL LETTER YAE
    pub const XK_Hangul_YAE: KeySym = KeySym(0x0ec2);
    /// U+3153 HANGUL LETTER EO
    pub const XK_Hangul_EO: KeySym = KeySym(0x0ec3);
    /// U+3154 HANGUL LETTER E
    pub const XK_Hangul_E: KeySym = KeySym(0x0ec4);
    /// U+3155 HANGUL LETTER YEO
    pub const XK_Hangul_YEO: KeySym = KeySym(0x0ec5);
    /// U+3156 HANGUL LETTER YE
    pub const XK_Hangul_YE: KeySym = KeySym(0x0ec6);
    /// U+3157 HANGUL LETTER O
    pub const XK_Hangul_O: KeySym = KeySym(0x0ec7);
    /// U+3158 HANGUL LETTER WA
    pub const XK_Hangul_WA: KeySym = KeySym(0x0ec8);
    /// U+3159 HANGUL LETTER WAE
    pub const XK_Hangul_WAE: KeySym = KeySym(0x0ec9);
    /// U+315A HANGUL LETTER OE
    pub const XK_Hangul_OE: KeySym = KeySym(0x0eca);
    /// U+315B HANGUL LETTER YO
    pub const XK_Hangul_YO: KeySym = KeySym(0x0ecb);
    /// U+315C HANGUL LETTER U
    pub const XK_Hangul_U: KeySym = KeySym(0x0ecc);
    /// U+315D HANGUL LETTER WEO
    pub const XK_Hangul_WEO: KeySym = KeySym(0x0ecd);
    /// U+315E HANGUL LETTER WE
    pub const XK_Hangul_WE: KeySym = KeySym(0x0ece);
    /// U+315F HANGUL LETTER WI
    pub const XK_Hangul_WI: KeySym = KeySym(0x0ecf);
    /// U+3160 HANGUL LETTER YU
    pub const XK_Hangul_YU: KeySym = KeySym(0x0ed0);
    /// U+3161 HANGUL LETTER EU
    pub const XK_Hangul_EU: KeySym = KeySym(0x0ed1);
    /// U+3162 HANGUL LETTER YI
    pub const XK_Hangul_YI: KeySym = KeySym(0x0ed2);
    /// U+3163 HANGUL LETTER I
    pub const XK_Hangul_I: KeySym = KeySym(0x0ed3);

    // Hangul syllable-final (JongSeong) Characters

    /// U+11A8 HANGUL JONGSEONG KIYEOK
    pub const XK_Hangul_J_Kiyeog: KeySym = KeySym(0x0ed4);
    /// U+11A9 HANGUL JONGSEONG SSANGKIYEOK
    pub const XK_Hangul_J_SsangKiyeog: KeySym = KeySym(0x0ed5);
    /// U+11AA HANGUL JONGSEONG KIYEOK-SIOS
    pub const XK_Hangul_J_KiyeogSios: KeySym = KeySym(0x0ed6);
    /// U+11AB HANGUL JONGSEONG NIEUN
    pub const XK_Hangul_J_Nieun: KeySym = KeySym(0x0ed7);
    /// U+11AC HANGUL JONGSEONG NIEUN-CIEUC
    pub const XK_Hangul_J_NieunJieuj: KeySym = KeySym(0x0ed8);
    /// U+11AD HANGUL JONGSEONG NIEUN-HIEUH
    pub const XK_Hangul_J_NieunHieuh: KeySym = KeySym(0x0ed9);
    /// U+11AE HANGUL JONGSEONG TIKEUT
    pub const XK_Hangul_J_Dikeud: KeySym = KeySym(0x0eda);
    /// U+11AF HANGUL JONGSEONG RIEUL
    pub const XK_Hangul_J_Rieul: KeySym = KeySym(0x0edb);
    /// U+11B0 HANGUL JONGSEONG RIEUL-KIYEOK
    pub const XK_Hangul_J_RieulKiyeog: KeySym = KeySym(0x0edc);
    /// U+11B1 HANGUL JONGSEONG RIEUL-MIEUM
    pub const XK_Hangul_J_RieulMieum: KeySym = KeySym(0x0edd);
    /// U+11B2 HANGUL JONGSEONG RIEUL-PIEUP
    pub const XK_Hangul_J_RieulPieub: KeySym = KeySym(0x0ede);
    /// U+11B3 HANGUL JONGSEONG RIEUL-SIOS
    pub const XK_Hangul_J_RieulSios: KeySym = KeySym(0x0edf);
    /// U+11B4 HANGUL JONGSEONG RIEUL-THIEUTH
    pub const XK_Hangul_J_RieulTieut: KeySym = KeySym(0x0ee0);
    /// U+11B5 HANGUL JONGSEONG RIEUL-PHIEUPH
    pub const XK_Hangul_J_RieulPhieuf: KeySym = KeySym(0x0ee1);
    /// U+11B6 HANGUL JONGSEONG RIEUL-HIEUH
    pub const XK_Hangul_J_RieulHieuh: KeySym = KeySym(0x0ee2);
    /// U+11B7 HANGUL JONGSEONG MIEUM
    pub const XK_Hangul_J_Mieum: KeySym = KeySym(0x0ee3);
    /// U+11B8 HANGUL JONGSEONG PIEUP
    pub const XK_Hangul_J_Pieub: KeySym = KeySym(0x0ee4);
    /// U+11B9 HANGUL JONGSEONG PIEUP-SIOS
    pub const XK_Hangul_J_PieubSios: KeySym = KeySym(0x0ee5);
    /// U+11BA HANGUL JONGSEONG SIOS
    pub const XK_Hangul_J_Sios: KeySym = KeySym(0x0ee6);
    /// U+11BB HANGUL JONGSEONG SSANGSIOS
    pub const XK_Hangul_J_SsangSios: KeySym = KeySym(0x0ee7);
    /// U+11BC HANGUL JONGSEONG IEUNG
    pub const XK_Hangul_J_Ieung: KeySym = KeySym(0x0ee8);
    /// U+11BD HANGUL JONGSEONG CIEUC
    pub const XK_Hangul_J_Jieuj: KeySym = KeySym(0x0ee9);
    /// U+11BE HANGUL JONGSEONG CHIEUCH
    pub const XK_Hangul_J_Cieuc: KeySym = KeySym(0x0eea);
    /// U+11BF HANGUL JONGSEONG KHIEUKH
    pub const XK_Hangul_J_Khieuq: KeySym = KeySym(0x0eeb);
    /// U+11C0 HANGUL JONGSEONG THIEUTH
    pub const XK_Hangul_J_Tieut: KeySym = KeySym(0x0eec);
    /// U+11C1 HANGUL JONGSEONG PHIEUPH
    pub const XK_Hangul_J_Phieuf: KeySym = KeySym(0x0eed);
    /// U+11C2 HANGUL JONGSEONG HIEUH
    pub const XK_Hangul_J_Hieuh: KeySym = KeySym(0x0eee);

    // Ancient Hangul Consonant Characters

    /// U+316D HANGUL LETTER RIEUL-YEORINHIEUH
    pub const XK_Hangul_RieulYeorinHieuh: KeySym = KeySym(0x0eef);
    /// U+3171 HANGUL LETTER KAPYEOUNMIEUM
    pub const XK_Hangul_SunkyeongeumMieum: KeySym = KeySym(0x0ef0);
    /// U+3178 HANGUL LETTER KAPYEOUNPIEUP
    pub const XK_Hangul_SunkyeongeumPieub: KeySym = KeySym(0x0ef1);
    /// U+317F HANGUL LETTER PANSIOS
    pub const XK_Hangul_PanSios: KeySym = KeySym(0x0ef2);
    /// U+3181 HANGUL LETTER YESIEUNG
    pub const XK_Hangul_KkogjiDalrinIeung: KeySym = KeySym(0x0ef3);
    /// U+3184 HANGUL LETTER KAPYEOUNPHIEUPH
    pub const XK_Hangul_SunkyeongeumPhieuf: KeySym = KeySym(0x0ef4);
    /// U+3186 HANGUL LETTER YEORINHIEUH
    pub const XK_Hangul_YeorinHieuh: KeySym = KeySym(0x0ef5);

    /* Ancient Hangul Vowel Characters */
    /// U+318D HANGUL LETTER ARAEA
    pub const XK_Hangul_AraeA: KeySym = KeySym(0x0ef6);
    /// U+318E HANGUL LETTER ARAEAE
    pub const XK_Hangul_AraeAE: KeySym = KeySym(0x0ef7);

    // Ancient Hangul syllable-final (JongSeong) Characters

    /// U+11EB HANGUL JONGSEONG PANSIOS
    pub const XK_Hangul_J_PanSios: KeySym = KeySym(0x0ef8);
    /// U+11F0 HANGUL JONGSEONG YESIEUNG
    pub const XK_Hangul_J_KkogjiDalrinIeung: KeySym = KeySym(0x0ef9);
    /// U+11F9 HANGUL JONGSEONG YEORINHIEUH
    pub const XK_Hangul_J_YeorinHieuh: KeySym = KeySym(0x0efa);

    ///(U+20A9 WON SIGN (Korean currency symbol)
    pub const XK_Korean_Won: KeySym = KeySym(0x0eff);

    // == Keyboard (XKB) Extension function and modifier keys == //
    // (from Appendix C of "The X Keyboard Extension: Protocol Specification")

    pub const XK_ISO_Lock: KeySym = KeySym(0xfe01);
    pub const XK_ISO_Level2_Latch: KeySym = KeySym(0xfe02);
    pub const XK_ISO_Level3_Shift: KeySym = KeySym(0xfe03);
    pub const XK_ISO_Level3_Latch: KeySym = KeySym(0xfe04);
    pub const XK_ISO_Level3_Lock: KeySym = KeySym(0xfe05);
    pub const XK_ISO_Level5_Shift: KeySym = KeySym(0xfe11);
    pub const XK_ISO_Level5_Latch: KeySym = KeySym(0xfe12);
    pub const XK_ISO_Level5_Lock: KeySym = KeySym(0xfe13);
    /// Alias for XK_Mode_switch
    pub const XK_ISO_Group_Shift: KeySym = KeySym(0xff7e);
    pub const XK_ISO_Group_Latch: KeySym = KeySym(0xfe06);
    pub const XK_ISO_Group_Lock: KeySym = KeySym(0xfe07);
    pub const XK_ISO_Next_Group: KeySym = KeySym(0xfe08);
    pub const XK_ISO_Next_Group_Lock: KeySym = KeySym(0xfe09);
    pub const XK_ISO_Prev_Group: KeySym = KeySym(0xfe0a);
    pub const XK_ISO_Prev_Group_Lock: KeySym = KeySym(0xfe0b);
    pub const XK_ISO_First_Group: KeySym = KeySym(0xfe0c);
    pub const XK_ISO_First_Group_Lock: KeySym = KeySym(0xfe0d);
    pub const XK_ISO_Last_Group: KeySym = KeySym(0xfe0e);
    pub const XK_ISO_Last_Group_Lock: KeySym = KeySym(0xfe0f);

    pub const XK_ISO_Left_Tab: KeySym = KeySym(0xfe20);
    pub const XK_ISO_Move_Line_Up: KeySym = KeySym(0xfe21);
    pub const XK_ISO_Move_Line_Down: KeySym = KeySym(0xfe22);
    pub const XK_ISO_Partial_Line_Up: KeySym = KeySym(0xfe23);
    pub const XK_ISO_Partial_Line_Down: KeySym = KeySym(0xfe24);
    pub const XK_ISO_Partial_Space_Left: KeySym = KeySym(0xfe25);
    pub const XK_ISO_Partial_Space_Right: KeySym = KeySym(0xfe26);
    pub const XK_ISO_Set_Margin_Left: KeySym = KeySym(0xfe27);
    pub const XK_ISO_Set_Margin_Right: KeySym = KeySym(0xfe28);
    pub const XK_ISO_Release_Margin_Left: KeySym = KeySym(0xfe29);
    pub const XK_ISO_Release_Margin_Right: KeySym = KeySym(0xfe2a);
    pub const XK_ISO_Release_Both_Margins: KeySym = KeySym(0xfe2b);
    pub const XK_ISO_Fast_Cursor_Left: KeySym = KeySym(0xfe2c);
    pub const XK_ISO_Fast_Cursor_Right: KeySym = KeySym(0xfe2d);
    pub const XK_ISO_Fast_Cursor_Up: KeySym = KeySym(0xfe2e);
    pub const XK_ISO_Fast_Cursor_Down: KeySym = KeySym(0xfe2f);
    pub const XK_ISO_Continuous_Underline: KeySym = KeySym(0xfe30);
    pub const XK_ISO_Discontinuous_Underline: KeySym = KeySym(0xfe31);
    pub const XK_ISO_Emphasize: KeySym = KeySym(0xfe32);
    pub const XK_ISO_Center_Object: KeySym = KeySym(0xfe33);
    pub const XK_ISO_Enter: KeySym = KeySym(0xfe34);

    pub const XK_dead_grave: KeySym = KeySym(0xfe50);
    pub const XK_dead_acute: KeySym = KeySym(0xfe51);
    pub const XK_dead_circumflex: KeySym = KeySym(0xfe52);
    pub const XK_dead_tilde: KeySym = KeySym(0xfe53);
    /// alias for dead_tilde
    pub const XK_dead_perispomeni: KeySym = KeySym(0xfe53);
    pub const XK_dead_macron: KeySym = KeySym(0xfe54);
    pub const XK_dead_breve: KeySym = KeySym(0xfe55);
    pub const XK_dead_abovedot: KeySym = KeySym(0xfe56);
    pub const XK_dead_diaeresis: KeySym = KeySym(0xfe57);
    pub const XK_dead_abovering: KeySym = KeySym(0xfe58);
    pub const XK_dead_doubleacute: KeySym = KeySym(0xfe59);
    pub const XK_dead_caron: KeySym = KeySym(0xfe5a);
    pub const XK_dead_cedilla: KeySym = KeySym(0xfe5b);
    pub const XK_dead_ogonek: KeySym = KeySym(0xfe5c);
    pub const XK_dead_iota: KeySym = KeySym(0xfe5d);
    pub const XK_dead_voiced_sound: KeySym = KeySym(0xfe5e);
    pub const XK_dead_semivoiced_sound: KeySym = KeySym(0xfe5f);
    pub const XK_dead_belowdot: KeySym = KeySym(0xfe60);
    pub const XK_dead_hook: KeySym = KeySym(0xfe61);
    pub const XK_dead_horn: KeySym = KeySym(0xfe62);
    pub const XK_dead_stroke: KeySym = KeySym(0xfe63);
    pub const XK_dead_abovecomma: KeySym = KeySym(0xfe64);
    /// alias for dead_abovecomma
    pub const XK_dead_psili: KeySym = KeySym(0xfe64);
    pub const XK_dead_abovereversedcomma: KeySym = KeySym(0xfe65);
    /// alias for dead_abovereversedcomma
    pub const XK_dead_dasia: KeySym = KeySym(0xfe65);
    pub const XK_dead_doublegrave: KeySym = KeySym(0xfe66);
    pub const XK_dead_belowring: KeySym = KeySym(0xfe67);
    pub const XK_dead_belowmacron: KeySym = KeySym(0xfe68);
    pub const XK_dead_belowcircumflex: KeySym = KeySym(0xfe69);
    pub const XK_dead_belowtilde: KeySym = KeySym(0xfe6a);
    pub const XK_dead_belowbreve: KeySym = KeySym(0xfe6b);
    pub const XK_dead_belowdiaeresis: KeySym = KeySym(0xfe6c);
    pub const XK_dead_invertedbreve: KeySym = KeySym(0xfe6d);
    pub const XK_dead_belowcomma: KeySym = KeySym(0xfe6e);
    pub const XK_dead_currency: KeySym = KeySym(0xfe6f);

    // Dead vowels for universal syllable entry

    pub const XK_dead_a: KeySym = KeySym(0xfe80);
    pub const XK_dead_A: KeySym = KeySym(0xfe81);
    pub const XK_dead_e: KeySym = KeySym(0xfe82);
    pub const XK_dead_E: KeySym = KeySym(0xfe83);
    pub const XK_dead_i: KeySym = KeySym(0xfe84);
    pub const XK_dead_I: KeySym = KeySym(0xfe85);
    pub const XK_dead_o: KeySym = KeySym(0xfe86);
    pub const XK_dead_O: KeySym = KeySym(0xfe87);
    pub const XK_dead_u: KeySym = KeySym(0xfe88);
    pub const XK_dead_U: KeySym = KeySym(0xfe89);
    pub const XK_dead_schwa: KeySym = KeySym(0xfe8a);
    pub const XK_dead_SCHWA: KeySym = KeySym(0xfe8b);

    pub const XK_dead_greek: KeySym = KeySym(0xfe8c);

    pub const XK_First_Virtual_Screen: KeySym = KeySym(0xfed0);
    pub const XK_Prev_Virtual_Screen: KeySym = KeySym(0xfed1);
    pub const XK_Next_Virtual_Screen: KeySym = KeySym(0xfed2);
    pub const XK_Last_Virtual_Screen: KeySym = KeySym(0xfed4);
    pub const XK_Terminate_Server: KeySym = KeySym(0xfed5);

    pub const XK_AccessX_Enable: KeySym = KeySym(0xfe70);
    pub const XK_AccessX_Feedback_Enable: KeySym = KeySym(0xfe71);
    pub const XK_RepeatKeys_Enable: KeySym = KeySym(0xfe72);
    pub const XK_SlowKeys_Enable: KeySym = KeySym(0xfe73);
    pub const XK_BounceKeys_Enable: KeySym = KeySym(0xfe74);
    pub const XK_StickyKeys_Enable: KeySym = KeySym(0xfe75);
    pub const XK_MouseKeys_Enable: KeySym = KeySym(0xfe76);
    pub const XK_MouseKeys_Accel_Enable: KeySym = KeySym(0xfe77);
    pub const XK_Overlay1_Enable: KeySym = KeySym(0xfe78);
    pub const XK_Overlay2_Enable: KeySym = KeySym(0xfe79);
    pub const XK_AudibleBell_Enable: KeySym = KeySym(0xfe7a);

    pub const XK_Pointer_Left: KeySym = KeySym(0xfee0);
    pub const XK_Pointer_Right: KeySym = KeySym(0xfee1);
    pub const XK_Pointer_Up: KeySym = KeySym(0xfee2);
    pub const XK_Pointer_Down: KeySym = KeySym(0xfee3);
    pub const XK_Pointer_UpLeft: KeySym = KeySym(0xfee4);
    pub const XK_Pointer_UpRight: KeySym = KeySym(0xfee5);
    pub const XK_Pointer_DownLeft: KeySym = KeySym(0xfee6);
    pub const XK_Pointer_DownRight: KeySym = KeySym(0xfee7);
    pub const XK_Pointer_Button_Dflt: KeySym = KeySym(0xfee8);
    pub const XK_Pointer_Button1: KeySym = KeySym(0xfee9);
    pub const XK_Pointer_Button2: KeySym = KeySym(0xfeea);
    pub const XK_Pointer_Button3: KeySym = KeySym(0xfeeb);
    pub const XK_Pointer_Button4: KeySym = KeySym(0xfeec);
    pub const XK_Pointer_Button5: KeySym = KeySym(0xfeed);
    pub const XK_Pointer_DblClick_Dflt: KeySym = KeySym(0xfeee);
    pub const XK_Pointer_DblClick1: KeySym = KeySym(0xfeef);
    pub const XK_Pointer_DblClick2: KeySym = KeySym(0xfef0);
    pub const XK_Pointer_DblClick3: KeySym = KeySym(0xfef1);
    pub const XK_Pointer_DblClick4: KeySym = KeySym(0xfef2);
    pub const XK_Pointer_DblClick5: KeySym = KeySym(0xfef3);
    pub const XK_Pointer_Drag_Dflt: KeySym = KeySym(0xfef4);
    pub const XK_Pointer_Drag1: KeySym = KeySym(0xfef5);
    pub const XK_Pointer_Drag2: KeySym = KeySym(0xfef6);
    pub const XK_Pointer_Drag3: KeySym = KeySym(0xfef7);
    pub const XK_Pointer_Drag4: KeySym = KeySym(0xfef8);
    pub const XK_Pointer_Drag5: KeySym = KeySym(0xfefd);

    pub const XK_Pointer_EnableKeys: KeySym = KeySym(0xfef9);
    pub const XK_Pointer_Accelerate: KeySym = KeySym(0xfefa);
    pub const XK_Pointer_DfltBtnNext: KeySym = KeySym(0xfefb);
    pub const XK_Pointer_DfltBtnPrev: KeySym = KeySym(0xfefc);

    // Single-Stroke Multiple-Character N-Graph Keysyms For The X Input Method

    pub const XK_ch: KeySym = KeySym(0xfea0);
    pub const XK_Ch: KeySym = KeySym(0xfea1);
    pub const XK_CH: KeySym = KeySym(0xfea2);
    pub const XK_c_h: KeySym = KeySym(0xfea3);
    pub const XK_C_h: KeySym = KeySym(0xfea4);
    pub const XK_C_H: KeySym = KeySym(0xfea5);

    // Extra dead elements for German T3 layout

    pub const XK_dead_lowline: KeySym = KeySym(0xfe90);
    pub const XK_dead_aboveverticalline: KeySym = KeySym(0xfe91);
    pub const XK_dead_belowverticalline: KeySym = KeySym(0xfe92);
    pub const XK_dead_longsolidusoverlay: KeySym = KeySym(0xfe93);

    // == XK_CURRENCY ==

    /// U+20A0 EURO-CURRENCY SIGN
    pub const XK_EcuSign: KeySym = KeySym(0x10020a0);
    /// U+20A1 COLON SIGN
    pub const XK_ColonSign: KeySym = KeySym(0x10020a1);
    /// U+20A2 CRUZEIRO SIGN
    pub const XK_CruzeiroSign: KeySym = KeySym(0x10020a2);
    /// U+20A3 FRENCH FRANC SIGN
    pub const XK_FFrancSign: KeySym = KeySym(0x10020a3);
    /// U+20A4 LIRA SIGN
    pub const XK_LiraSign: KeySym = KeySym(0x10020a4);
    /// U+20A5 MILL SIGN
    pub const XK_MillSign: KeySym = KeySym(0x10020a5);
    /// U+20A6 NAIRA SIGN
    pub const XK_NairaSign: KeySym = KeySym(0x10020a6);
    /// U+20A7 PESETA SIGN
    pub const XK_PesetaSign: KeySym = KeySym(0x10020a7);
    /// U+20A8 RUPEE SIGN
    pub const XK_RupeeSign: KeySym = KeySym(0x10020a8);
    /// U+20A9 WON SIGN
    pub const XK_WonSign: KeySym = KeySym(0x10020a9);
    /// U+20AA NEW SHEQEL SIGN
    pub const XK_NewSheqelSign: KeySym = KeySym(0x10020aa);
    /// U+20AB DONG SIGN
    pub const XK_DongSign: KeySym = KeySym(0x10020ab);
    /// U+20AC EURO SIGN
    pub const XK_EuroSign: KeySym = KeySym(0x20ac);
}

/// Constants found in X11/XF86keysym.h
#[allow(non_upper_case_globals)]
impl KeySym {
    /// Mode Switch Lock
    ///
    /// This one is old, and not really used any more since XKB offers this
    /// functionality.
    pub const XF86XK_ModeLock: KeySym = KeySym(0x1008FF01);

    // == Backlight controls == //

    /// Monitor/panel brightness
    pub const XF86XK_MonBrightnessUp: KeySym = KeySym(0x1008FF02);
    /// Monitor/panel brightness
    pub const XF86XK_MonBrightnessDown: KeySym = KeySym(0x1008FF03);
    /// Keyboards may be lit    
    pub const XF86XK_KbdLightOnOff: KeySym = KeySym(0x1008FF04);
    /// Keyboards may be lit    
    pub const XF86XK_KbdBrightnessUp: KeySym = KeySym(0x1008FF05);
    /// Keyboards may be lit    
    pub const XF86XK_KbdBrightnessDown: KeySym = KeySym(0x1008FF06);
    /// Monitor/panel brightness
    pub const XF86XK_MonBrightnessCycle: KeySym = KeySym(0x1008FF07);

    // == Keys found on some "Internet" keyboards. == //

    /// System into standby mode  
    pub const XF86XK_Standby: KeySym = KeySym(0x1008FF10);
    /// Volume control down
    pub const XF86XK_AudioLowerVolume: KeySym = KeySym(0x1008FF11);
    /// Mute sound from the system
    pub const XF86XK_AudioMute: KeySym = KeySym(0x1008FF12);
    /// Volume control up
    pub const XF86XK_AudioRaiseVolume: KeySym = KeySym(0x1008FF13);
    /// Start playing of audio >  
    pub const XF86XK_AudioPlay: KeySym = KeySym(0x1008FF14);
    /// Stop playing audio        
    pub const XF86XK_AudioStop: KeySym = KeySym(0x1008FF15);
    /// Previous track            
    pub const XF86XK_AudioPrev: KeySym = KeySym(0x1008FF16);
    /// Next track                
    pub const XF86XK_AudioNext: KeySym = KeySym(0x1008FF17);
    /// Display user's home page  
    pub const XF86XK_HomePage: KeySym = KeySym(0x1008FF18);
    /// Invoke user's mail program
    pub const XF86XK_Mail: KeySym = KeySym(0x1008FF19);
    /// Start application         
    pub const XF86XK_Start: KeySym = KeySym(0x1008FF1A);
    /// Search                    
    pub const XF86XK_Search: KeySym = KeySym(0x1008FF1B);
    /// Record audio application  
    pub const XF86XK_AudioRecord: KeySym = KeySym(0x1008FF1C);

    // These are sometimes found on PDA's (e.g. Palm, PocketPC or elsewhere)

    /// Invoke calculator program
    pub const XF86XK_Calculator: KeySym = KeySym(0x1008FF1D);
    /// Invoke Memo taking program
    pub const XF86XK_Memo: KeySym = KeySym(0x1008FF1E);
    /// Invoke To Do List program
    pub const XF86XK_ToDoList: KeySym = KeySym(0x1008FF1F);
    /// Invoke Calendar program   
    pub const XF86XK_Calendar: KeySym = KeySym(0x1008FF20);
    /// Deep sleep the system     
    pub const XF86XK_PowerDown: KeySym = KeySym(0x1008FF21);
    /// Adjust screen contrast    
    pub const XF86XK_ContrastAdjust: KeySym = KeySym(0x1008FF22);
    /// Rocker switches exist up  
    pub const XF86XK_RockerUp: KeySym = KeySym(0x1008FF23);
    /// and down                  
    pub const XF86XK_RockerDown: KeySym = KeySym(0x1008FF24);
    /// and let you press them    
    pub const XF86XK_RockerEnter: KeySym = KeySym(0x1008FF25);

    // Some more "Internet" keyboard symbols

    /// Like back on a browser    
    pub const XF86XK_Back: KeySym = KeySym(0x1008FF26);
    /// Like forward on a browser
    pub const XF86XK_Forward: KeySym = KeySym(0x1008FF27);
    /// Stop current operation    
    pub const XF86XK_Stop: KeySym = KeySym(0x1008FF28);
    /// Refresh the page          
    pub const XF86XK_Refresh: KeySym = KeySym(0x1008FF29);
    /// Power off system entirely
    pub const XF86XK_PowerOff: KeySym = KeySym(0x1008FF2A);
    /// Wake up system from sleep
    pub const XF86XK_WakeUp: KeySym = KeySym(0x1008FF2B);
    /// Eject device (e.g. DVD)   
    pub const XF86XK_Eject: KeySym = KeySym(0x1008FF2C);
    /// Invoke screensaver        
    pub const XF86XK_ScreenSaver: KeySym = KeySym(0x1008FF2D);
    /// Invoke web browser        
    pub const XF86XK_WWW: KeySym = KeySym(0x1008FF2E);
    /// Put system to sleep       
    pub const XF86XK_Sleep: KeySym = KeySym(0x1008FF2F);
    /// Show favorite locations   
    pub const XF86XK_Favorites: KeySym = KeySym(0x1008FF30);
    /// Pause audio playing       
    pub const XF86XK_AudioPause: KeySym = KeySym(0x1008FF31);
    /// Launch media collection app
    pub const XF86XK_AudioMedia: KeySym = KeySym(0x1008FF32);
    /// Display "My Computer" window
    pub const XF86XK_MyComputer: KeySym = KeySym(0x1008FF33);
    /// Display vendor home web site
    pub const XF86XK_VendorHome: KeySym = KeySym(0x1008FF34);
    /// Light bulb keys exist      
    pub const XF86XK_LightBulb: KeySym = KeySym(0x1008FF35);
    /// Display shopping web site  
    pub const XF86XK_Shop: KeySym = KeySym(0x1008FF36);
    /// Show history of web surfing
    pub const XF86XK_History: KeySym = KeySym(0x1008FF37);
    /// Open selected URL          
    pub const XF86XK_OpenURL: KeySym = KeySym(0x1008FF38);
    /// Add URL to favorites list
    pub const XF86XK_AddFavorite: KeySym = KeySym(0x1008FF39);
    /// Show "hot" links           
    pub const XF86XK_HotLinks: KeySym = KeySym(0x1008FF3A);
    /// Invoke brightness adj. UI  
    pub const XF86XK_BrightnessAdjust: KeySym = KeySym(0x1008FF3B);
    /// Display financial site     
    pub const XF86XK_Finance: KeySym = KeySym(0x1008FF3C);
    /// Display user's community   
    pub const XF86XK_Community: KeySym = KeySym(0x1008FF3D);
    /// "rewind" audio track       
    pub const XF86XK_AudioRewind: KeySym = KeySym(0x1008FF3E);
    /// ???
    pub const XF86XK_BackForward: KeySym = KeySym(0x1008FF3F);
    /// Launch Application         
    pub const XF86XK_Launch0: KeySym = KeySym(0x1008FF40);
    /// Launch Application         
    pub const XF86XK_Launch1: KeySym = KeySym(0x1008FF41);
    /// Launch Application         
    pub const XF86XK_Launch2: KeySym = KeySym(0x1008FF42);
    /// Launch Application         
    pub const XF86XK_Launch3: KeySym = KeySym(0x1008FF43);
    /// Launch Application         
    pub const XF86XK_Launch4: KeySym = KeySym(0x1008FF44);
    /// Launch Application         
    pub const XF86XK_Launch5: KeySym = KeySym(0x1008FF45);
    /// Launch Application         
    pub const XF86XK_Launch6: KeySym = KeySym(0x1008FF46);
    /// Launch Application         
    pub const XF86XK_Launch7: KeySym = KeySym(0x1008FF47);
    /// Launch Application         
    pub const XF86XK_Launch8: KeySym = KeySym(0x1008FF48);
    /// Launch Application         
    pub const XF86XK_Launch9: KeySym = KeySym(0x1008FF49);
    /// Launch Application         
    pub const XF86XK_LaunchA: KeySym = KeySym(0x1008FF4A);
    /// Launch Application         
    pub const XF86XK_LaunchB: KeySym = KeySym(0x1008FF4B);
    /// Launch Application         
    pub const XF86XK_LaunchC: KeySym = KeySym(0x1008FF4C);
    /// Launch Application         
    pub const XF86XK_LaunchD: KeySym = KeySym(0x1008FF4D);
    /// Launch Application         
    pub const XF86XK_LaunchE: KeySym = KeySym(0x1008FF4E);
    /// Launch Application         
    pub const XF86XK_LaunchF: KeySym = KeySym(0x1008FF4F);

    /// switch to application, left
    pub const XF86XK_ApplicationLeft: KeySym = KeySym(0x1008FF50);
    /// switch to application, right
    pub const XF86XK_ApplicationRight: KeySym = KeySym(0x1008FF51);
    /// Launch bookreader          
    pub const XF86XK_Book: KeySym = KeySym(0x1008FF52);
    /// Launch CD/DVD player       
    pub const XF86XK_CD: KeySym = KeySym(0x1008FF53);
    /// Launch Calculater          
    pub const XF86XK_Calculater: KeySym = KeySym(0x1008FF54);
    /// Clear window, screen       
    pub const XF86XK_Clear: KeySym = KeySym(0x1008FF55);
    /// Close window               
    pub const XF86XK_Close: KeySym = KeySym(0x1008FF56);
    /// Copy selection             
    pub const XF86XK_Copy: KeySym = KeySym(0x1008FF57);
    /// Cut selection              
    pub const XF86XK_Cut: KeySym = KeySym(0x1008FF58);
    /// Output switch key          
    pub const XF86XK_Display: KeySym = KeySym(0x1008FF59);
    /// Launch DOS (emulation)     
    pub const XF86XK_DOS: KeySym = KeySym(0x1008FF5A);
    /// Open documents window      
    pub const XF86XK_Documents: KeySym = KeySym(0x1008FF5B);
    /// Launch spread sheet        
    pub const XF86XK_Excel: KeySym = KeySym(0x1008FF5C);
    /// Launch file explorer       
    pub const XF86XK_Explorer: KeySym = KeySym(0x1008FF5D);
    /// Launch game                
    pub const XF86XK_Game: KeySym = KeySym(0x1008FF5E);
    /// Go to URL                  
    pub const XF86XK_Go: KeySym = KeySym(0x1008FF5F);
    /// Logitech iTouch- don't use
    pub const XF86XK_iTouch: KeySym = KeySym(0x1008FF60);
    /// Log off system             
    pub const XF86XK_LogOff: KeySym = KeySym(0x1008FF61);
    /// ??                         
    pub const XF86XK_Market: KeySym = KeySym(0x1008FF62);
    /// enter meeting in calendar  
    pub const XF86XK_Meeting: KeySym = KeySym(0x1008FF63);
    /// distinguish keyboard from PB
    pub const XF86XK_MenuKB: KeySym = KeySym(0x1008FF65);
    /// distinguish PB from keyboard
    pub const XF86XK_MenuPB: KeySym = KeySym(0x1008FF66);
    /// Favourites                 
    pub const XF86XK_MySites: KeySym = KeySym(0x1008FF67);
    /// New (folder, document...   
    pub const XF86XK_New: KeySym = KeySym(0x1008FF68);
    /// News                       
    pub const XF86XK_News: KeySym = KeySym(0x1008FF69);
    /// Office home (old Staroffice
    pub const XF86XK_OfficeHome: KeySym = KeySym(0x1008FF6A);
    /// Open                       
    pub const XF86XK_Open: KeySym = KeySym(0x1008FF6B);
    /// ??
    pub const XF86XK_Option: KeySym = KeySym(0x1008FF6C);
    /// Paste                      
    pub const XF86XK_Paste: KeySym = KeySym(0x1008FF6D);
    /// Launch phone; dial number  
    pub const XF86XK_Phone: KeySym = KeySym(0x1008FF6E);
    /// Compaq's Q - don't use     
    pub const XF86XK_Q: KeySym = KeySym(0x1008FF70);
    /// Reply e.g., mail           
    pub const XF86XK_Reply: KeySym = KeySym(0x1008FF72);
    /// Reload web page, file, etc.
    pub const XF86XK_Reload: KeySym = KeySym(0x1008FF73);
    /// Rotate windows e.g. xrandr
    pub const XF86XK_RotateWindows: KeySym = KeySym(0x1008FF74);
    /// don't use                  
    pub const XF86XK_RotationPB: KeySym = KeySym(0x1008FF75);
    /// don't use                  
    pub const XF86XK_RotationKB: KeySym = KeySym(0x1008FF76);
    /// Save (file, document, state
    pub const XF86XK_Save: KeySym = KeySym(0x1008FF77);
    /// Scroll window/contents up  
    pub const XF86XK_ScrollUp: KeySym = KeySym(0x1008FF78);
    /// Scroll window/contents down
    pub const XF86XK_ScrollDown: KeySym = KeySym(0x1008FF79);
    /// Use XKB mouse keys instead  
    pub const XF86XK_ScrollClick: KeySym = KeySym(0x1008FF7A);
    /// Send mail, file, object    
    pub const XF86XK_Send: KeySym = KeySym(0x1008FF7B);
    /// Spell checker              
    pub const XF86XK_Spell: KeySym = KeySym(0x1008FF7C);
    /// Split window or screen     
    pub const XF86XK_SplitScreen: KeySym = KeySym(0x1008FF7D);
    /// Get support (??)           
    pub const XF86XK_Support: KeySym = KeySym(0x1008FF7E);
    /// Show tasks
    pub const XF86XK_TaskPane: KeySym = KeySym(0x1008FF7F);
    /// Launch terminal emulator   
    pub const XF86XK_Terminal: KeySym = KeySym(0x1008FF80);
    /// toolbox of desktop/app.    
    pub const XF86XK_Tools: KeySym = KeySym(0x1008FF81);
    /// ??
    pub const XF86XK_Travel: KeySym = KeySym(0x1008FF82);
    /// ??
    pub const XF86XK_UserPB: KeySym = KeySym(0x1008FF84);
    /// ??
    pub const XF86XK_User1KB: KeySym = KeySym(0x1008FF85);
    /// ??
    pub const XF86XK_User2KB: KeySym = KeySym(0x1008FF86);
    /// Launch video player      
    pub const XF86XK_Video: KeySym = KeySym(0x1008FF87);
    /// button from a mouse wheel
    pub const XF86XK_WheelButton: KeySym = KeySym(0x1008FF88);
    /// Launch word processor    
    pub const XF86XK_Word: KeySym = KeySym(0x1008FF89);
    pub const XF86XK_Xfer: KeySym = KeySym(0x1008FF8A);
    /// zoom in view, map, etc.  
    pub const XF86XK_ZoomIn: KeySym = KeySym(0x1008FF8B);
    /// zoom out view, map, etc.
    pub const XF86XK_ZoomOut: KeySym = KeySym(0x1008FF8C);

    /// mark yourself as away    
    pub const XF86XK_Away: KeySym = KeySym(0x1008FF8D);
    /// as in instant messaging  
    pub const XF86XK_Messenger: KeySym = KeySym(0x1008FF8E);
    /// Launch web camera app.   
    pub const XF86XK_WebCam: KeySym = KeySym(0x1008FF8F);
    /// Forward in mail          
    pub const XF86XK_MailForward: KeySym = KeySym(0x1008FF90);
    /// Show pictures            
    pub const XF86XK_Pictures: KeySym = KeySym(0x1008FF91);
    /// Launch music application
    pub const XF86XK_Music: KeySym = KeySym(0x1008FF92);

    /// Display battery information
    pub const XF86XK_Battery: KeySym = KeySym(0x1008FF93);
    /// Enable/disable Bluetooth   
    pub const XF86XK_Bluetooth: KeySym = KeySym(0x1008FF94);
    /// Enable/disable WLAN        
    pub const XF86XK_WLAN: KeySym = KeySym(0x1008FF95);
    /// Enable/disable UWB
    pub const XF86XK_UWB: KeySym = KeySym(0x1008FF96);

    /// fast-forward audio track   
    pub const XF86XK_AudioForward: KeySym = KeySym(0x1008FF97);
    /// toggle repeat mode         
    pub const XF86XK_AudioRepeat: KeySym = KeySym(0x1008FF98);
    /// toggle shuffle mode        
    pub const XF86XK_AudioRandomPlay: KeySym = KeySym(0x1008FF99);
    /// cycle through subtitle     
    pub const XF86XK_Subtitle: KeySym = KeySym(0x1008FF9A);
    /// cycle through audio tracks
    pub const XF86XK_AudioCycleTrack: KeySym = KeySym(0x1008FF9B);
    /// cycle through angles       
    pub const XF86XK_CycleAngle: KeySym = KeySym(0x1008FF9C);
    /// video: go one frame back   
    pub const XF86XK_FrameBack: KeySym = KeySym(0x1008FF9D);
    /// video: go one frame forward
    pub const XF86XK_FrameForward: KeySym = KeySym(0x1008FF9E);
    /// display, or shows an entry for time seeking
    pub const XF86XK_Time: KeySym = KeySym(0x1008FF9F);
    /// Select button on joypads and remotes
    pub const XF86XK_Select: KeySym = KeySym(0x1008FFA0);
    /// Show a view options/properties
    pub const XF86XK_View: KeySym = KeySym(0x1008FFA1);
    /// Go to a top-level menu in a video
    pub const XF86XK_TopMenu: KeySym = KeySym(0x1008FFA2);

    /// Red button                 
    pub const XF86XK_Red: KeySym = KeySym(0x1008FFA3);
    /// Green button               
    pub const XF86XK_Green: KeySym = KeySym(0x1008FFA4);
    /// Yellow button              
    pub const XF86XK_Yellow: KeySym = KeySym(0x1008FFA5);
    /// Blue button                
    pub const XF86XK_Blue: KeySym = KeySym(0x1008FFA6);

    /// Sleep to RAM               
    pub const XF86XK_Suspend: KeySym = KeySym(0x1008FFA7);
    /// Sleep to disk              
    pub const XF86XK_Hibernate: KeySym = KeySym(0x1008FFA8);
    /// Toggle between touchpad/trackstick
    pub const XF86XK_TouchpadToggle: KeySym = KeySym(0x1008FFA9);
    /// The touchpad got switched on
    pub const XF86XK_TouchpadOn: KeySym = KeySym(0x1008FFB0);
    /// The touchpad got switched off
    pub const XF86XK_TouchpadOff: KeySym = KeySym(0x1008FFB1);

    /// Mute the Mic from the system
    pub const XF86XK_AudioMicMute: KeySym = KeySym(0x1008FFB2);

    /// User defined keyboard related action
    pub const XF86XK_Keyboard: KeySym = KeySym(0x1008FFB3);

    /// Toggle WWAN (LTE, UMTS, etc.) radio
    pub const XF86XK_WWAN: KeySym = KeySym(0x1008FFB4);
    /// Toggle radios on/off
    pub const XF86XK_RFKill: KeySym = KeySym(0x1008FFB5);

    /// Select equalizer preset, e.g. theatre-mode
    pub const XF86XK_AudioPreset: KeySym = KeySym(0x1008FFB6);

    /// Toggle screen rotation lock on/off
    pub const XF86XK_RotationLockToggle: KeySym = KeySym(0x1008FFB7);

    /// Toggle fullscreen
    pub const XF86XK_FullScreen: KeySym = KeySym(0x1008FFB8);

    // == Keys for special action keys (hot keys) == //

    // Virtual terminals on some operating systems

    pub const XF86XK_Switch_VT_1: KeySym = KeySym(0x1008FE01);
    pub const XF86XK_Switch_VT_2: KeySym = KeySym(0x1008FE02);
    pub const XF86XK_Switch_VT_3: KeySym = KeySym(0x1008FE03);
    pub const XF86XK_Switch_VT_4: KeySym = KeySym(0x1008FE04);
    pub const XF86XK_Switch_VT_5: KeySym = KeySym(0x1008FE05);
    pub const XF86XK_Switch_VT_6: KeySym = KeySym(0x1008FE06);
    pub const XF86XK_Switch_VT_7: KeySym = KeySym(0x1008FE07);
    pub const XF86XK_Switch_VT_8: KeySym = KeySym(0x1008FE08);
    pub const XF86XK_Switch_VT_9: KeySym = KeySym(0x1008FE09);
    pub const XF86XK_Switch_VT_10: KeySym = KeySym(0x1008FE0A);
    pub const XF86XK_Switch_VT_11: KeySym = KeySym(0x1008FE0B);
    pub const XF86XK_Switch_VT_12: KeySym = KeySym(0x1008FE0C);

    /// force ungrab
    pub const XF86XK_Ungrab: KeySym = KeySym(0x1008FE20);
    /// kill application with grab
    pub const XF86XK_ClearGrab: KeySym = KeySym(0x1008FE21);
    /// next video mode available
    pub const XF86XK_Next_VMode: KeySym = KeySym(0x1008FE22);
    /// prev. video mode available
    pub const XF86XK_Prev_VMode: KeySym = KeySym(0x1008FE23);
    /// print window tree to log  
    pub const XF86XK_LogWindowTree: KeySym = KeySym(0x1008FE24);
    /// print all active grabs to log
    pub const XF86XK_LogGrabInfo: KeySym = KeySym(0x1008FE25);
}

/// Sun keyboard special
#[allow(non_upper_case_globals)]
impl KeySym {
    pub const SunXK_Copy: KeySym = KeySym(0x1005ff72);
    pub const SunXK_Open: KeySym = KeySym(0x1005ff73);
    pub const SunXK_Paste: KeySym = KeySym(0x1005ff74);
    pub const SunXK_Cut: KeySym = KeySym(0x1005ff75);
    pub const SunXK_AudioLowerVolume: KeySym = KeySym(0x1005ff77);
    pub const SunXK_AudioMute: KeySym = KeySym(0x1005ff78);
    pub const SunXK_AudioRaiseVolume: KeySym = KeySym(0x1005ff79);
    pub const SunXK_VideoLowerBrightness: KeySym = KeySym(0x1005ff7b);
    pub const SunXK_VideoRaiseBrightness: KeySym = KeySym(0x1005ff7c);
}
