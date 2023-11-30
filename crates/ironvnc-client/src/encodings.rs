use ironard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfoId, ArdDisplayInfoId2, ArdMvs};
use ironvnc::pdu::define_encoding_set;
use ironvnc::pdu::encoding::{Cursor, ExtendedClipboard, ExtendedDesktopSize, Raw, Zlib};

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
        ArdDisplayInfoId,
        ArdDisplayInfoId2,
        ArdCursorImageAlpha,
        ArdCursorPosition,
    }
}
