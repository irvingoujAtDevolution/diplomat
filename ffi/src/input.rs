use ffi::{KeyLocation, NamedKey};
use ironvnc::input::Keysym;

use crate::error::ffi::{IronVncError, IronVncErrorKind};

#[diplomat::bridge]
pub mod ffi {
    use ironvnc::input::Keysym;
    use tracing::debug;

    use super::to_keysym;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};
    pub enum NamedKey {
        Backspace,
        Tab,
        Clear,
        Enter,
        Pause,
        ScrollLock,
        PrintScreen,
        Escape,
        Delete,
        Compose,
        CodeInput,
        SingleCandidate,
        AllCandidates,
        PreviousCandidate,
        KanjiMode,
        NonConvert,
        Convert,
        Romaji,
        Hiragana,
        HiraganaKatakana,
        Zenkaku,
        Hankaku,
        ZenkakuHankaku,
        KanaMode,
        Alphanumeric,
        Home,
        ArrowLeft,
        ArrowUp,
        ArrowRight,
        ArrowDown,
        PageUp,
        PageDown,
        End,
        Select,
        Execute,
        Insert,
        Undo,
        Redo,
        ContextMenu,
        Find,
        Cancel,
        Help,
        ModeChange,
        NumLock,
        F1,
        F2,
        F3,
        F4,
        F5,
        F6,
        F7,
        F8,
        F9,
        F10,
        F11,
        F12,
        F13,
        F14,
        F15,
        F16,
        F17,
        F18,
        F19,
        F20,
        F21,
        F22,
        F23,
        F24,
        F25,
        F26,
        F27,
        F28,
        F29,
        F30,
        F31,
        F32,
        F33,
        F34,
        F35,
        Shift,
        Control,
        CapsLock,
        Alt,
        Super,
        Hyper,
        AltGraph,
        GroupNext,
        GroupPrevious,
        GroupFirst,
        GroupLast,
        EraseEof,
        Attn,
        Play,
        ExSel,
        CrSel,
        Space,
        BrightnessUp,
        BrightnessDown,
        Standby,
        AudioVolumeDown,
        AudioVolumeUp,
        MediaPlay,
        MediaStop,
        MediaTrackPrevious,
        MediaTrackNext,
        BrowserHome,
        LaunchMail,
        BrowserSearch,
        MediaRecord,
        LaunchApplication2,
        LaunchCalendar,
        Power,
        BrowserBack,
        BrowserForward,
        BrowserRefresh,
        WakeUp,
        Eject,
        LaunchScreenSaver,
        LaunchWebBrowser,
        BrowserFavorites,
        MediaPause,
        LaunchApplication1,
        MediaRewind,
        Close,
        Copy,
        Cut,
        LaunchSpreadsheet,
        LogOff,
        New,
        Open,
        Paste,
        LaunchPhone,
        MailReply,
        Save,
        MailSend,
        SpellCheck,
        SplitScreenToggle,
        LaunchMediaPlayer,
        LaunchWordProcessor,
        ZoomIn,
        ZoomOut,
        LaunchWebCam,
        MailForward,
        LaunchMusicPlayer,
        MediaFastForward,
        RandomToggle,
        Subtitle,
        MediaAudioTrack,
        Hibernate,
        AudioVolumeMute,
        VideoModeNext,
    }

    #[derive(Eq, PartialEq)]
    pub enum KeyLocation {
        Standard,
        Left,
        Right,
        Numpad,
    }

    #[diplomat::opaque]
    #[derive(Debug)]
    pub struct Key {
        pub keysym: Keysym,
    }

    #[diplomat::opaque]
    pub struct KeyCreator;

    impl KeyCreator {
        pub fn new() -> Box<KeyCreator> {
            Box::new(KeyCreator)
        }

        pub fn from_named_key(key: NamedKey, key_location: KeyLocation) -> Result<Box<Key>, Box<IronVncError>> {
            Ok(Box::new(Key {
                keysym: to_keysym(key, key_location)?,
            }))
        }

        pub fn from_char(c: u32) -> Result<Box<Key>, Box<IronVncError>> {
            debug!(c, "Creating key from char");
            let c = char::from_u32(c).ok_or(IronVncErrorKind::Generic)?;
            let res = Box::new(Key {
                keysym: Keysym::from_char(c),
            });
            debug!(?res, "Created key from char");
            Ok(res)
        }

        /// Creates a key from a raw X11 keysym value. Unlike `from_char`, this accepts the full
        /// keysym space (e.g. the 0xFF00 block: keypad, lock, and other non-character keys), so
        /// callers holding an X11 keysym do not have to round-trip it through a `char`.
        pub fn from_keysym(keysym: u32) -> Box<Key> {
            Box::new(Key {
                keysym: Keysym::new(keysym),
            })
        }
    }

    pub enum MouseButton {
        Left,
        Middle,
        Right,
        X1,
        X2,
    }

    pub enum TouchPhase {
        Started,
        Moved,
        Ended,
        Cancelled,
    }
}

impl From<ironvnc::input::TouchPhase> for ffi::TouchPhase {
    fn from(value: ironvnc::input::TouchPhase) -> Self {
        match value {
            ironvnc::input::TouchPhase::Started => ffi::TouchPhase::Started,
            ironvnc::input::TouchPhase::Moved => ffi::TouchPhase::Moved,
            ironvnc::input::TouchPhase::Ended => ffi::TouchPhase::Ended,
            ironvnc::input::TouchPhase::Cancelled => ffi::TouchPhase::Cancelled,
        }
    }
}

impl From<ffi::TouchPhase> for ironvnc::input::TouchPhase {
    fn from(val: ffi::TouchPhase) -> Self {
        match val {
            ffi::TouchPhase::Started => ironvnc::input::TouchPhase::Started,
            ffi::TouchPhase::Moved => ironvnc::input::TouchPhase::Moved,
            ffi::TouchPhase::Ended => ironvnc::input::TouchPhase::Ended,
            ffi::TouchPhase::Cancelled => ironvnc::input::TouchPhase::Cancelled,
        }
    }
}

impl From<ironvnc::input::MouseButton> for ffi::MouseButton {
    fn from(value: ironvnc::input::MouseButton) -> Self {
        match value {
            ironvnc::input::MouseButton::Left => ffi::MouseButton::Left,
            ironvnc::input::MouseButton::Middle => ffi::MouseButton::Middle,
            ironvnc::input::MouseButton::Right => ffi::MouseButton::Right,
            ironvnc::input::MouseButton::X1 => ffi::MouseButton::X1,
            ironvnc::input::MouseButton::X2 => ffi::MouseButton::X2,
        }
    }
}

impl From<ffi::MouseButton> for ironvnc::input::MouseButton {
    fn from(val: ffi::MouseButton) -> Self {
        match val {
            ffi::MouseButton::Left => ironvnc::input::MouseButton::Left,
            ffi::MouseButton::Middle => ironvnc::input::MouseButton::Middle,
            ffi::MouseButton::Right => ironvnc::input::MouseButton::Right,
            ffi::MouseButton::X1 => ironvnc::input::MouseButton::X1,
            ffi::MouseButton::X2 => ironvnc::input::MouseButton::X2,
        }
    }
}

fn to_keysym(named_key: NamedKey, location: KeyLocation) -> Result<Keysym, Box<IronVncError>> {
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
        _ => return Err(IronVncErrorKind::UnknownKeyboardKey.into()),
    };

    Ok(keysym)
}
