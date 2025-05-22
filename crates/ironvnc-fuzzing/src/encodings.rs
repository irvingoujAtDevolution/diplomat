use ironard_pdu::{
    ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdMvs, Zlib16Gray, ZlibHalftone,
    ZlibThousands,
};
use ironvnc_core::define_encoding_set;
use ironvnc_rfbext_pdu::encoding::{Hextile, Zlib};
use ironvnc_rfbext_pdu::screen::ExtendedDesktopSize;
use ironvnc_rfc6143_pdu::encoding::{Cursor, Raw};
use ironvnc_vmware_pdu::server_messages::{VmrcCacheUpdate, VmrcCursorUpdate};

define_encoding_set! {
    /// The set of all encodings supported by IronVNC
    pub struct FuzzEncodingSet => enum FuzzEncoding {
        Raw,
        Zlib,
        Hextile,
        Cursor,
        ExtendedDesktopSize,
        ZlibHalftone,
        Zlib16Gray,
        ZlibThousands,
        ArdMvs,
        ArdDisplayInfo,
        ArdDisplayInfo2,
        ArdCursorImageAlpha,
        ArdCursorPosition,
        VmrcCacheUpdate,
        VmrcCursorUpdate,
    }
}
