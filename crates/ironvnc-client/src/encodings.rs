use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdMvs};
use ironvnc::pdu::define_encoding_set;
use ironvnc::pdu::encoding::{Cursor, ExtendedClipboard, Raw, Zlib};
use ironvnc::pdu::screen::ExtendedDesktopSize;

define_encoding_set! {
    /// Encoding set supported by IronVNC client
    pub struct IronEncodingSet => enum IronEncoding {
        // -- Encodings -- //
        // The order in which we specify them is used as a hint to the server for the client preference.
        ArdMvs,
        Zlib,
        Raw,

        // -- Pseudo-encodings -- //
        // The order doesn’t matter.
        Cursor,
        ExtendedDesktopSize,
        ExtendedClipboard,
        ArdDisplayInfo,
        ArdDisplayInfo2,
        ArdCursorImageAlpha,
        ArdCursorPosition,
    }
}
