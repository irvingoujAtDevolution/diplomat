use ironvnc::ard_pdu::{ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdMvs, ZlibHalftone};
use ironvnc::core::define_encoding_set;
use ironvnc::rfbext_pdu::continuous_updates::ContinuousUpdates;
use ironvnc::rfbext_pdu::copy_rect::CopyRect;
use ironvnc::rfbext_pdu::desktop_name::DesktopName;
use ironvnc::rfbext_pdu::encoding::{ExtendedClipboard, Hextile, JpegHigh, JpegLow, Tight, TightPng, Zlib};
use ironvnc::rfbext_pdu::fence::Fence;
use ironvnc::rfbext_pdu::last_rect::LastRect;
use ironvnc::rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize};
use ironvnc::rfc6143_pdu::encoding::{Cursor, Raw};
use ironvnc::vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCursorPosition, VmrcCursorState, VmrcCursorUpdate, VmrcKeyRepeatInfo, VmrcLedState,
    VmrcServerCaps, VmrcStampUpdate,
};

define_encoding_set! {
    /// Encoding set supported by IronVNC native viewer
    pub struct IronEncodingSet => enum IronEncoding {
        // -- Encodings -- //
        // The order in which we specify them is used as a hint to the server for the client preference.
        ArdMvs,
        ZlibHalftone,
        TightPng,
        Tight,
        Zlib,
        Hextile,
        Raw,
        CopyRect,

        // -- Pseudo-encodings -- //
        // The order doesn’t matter.
        Cursor,
        ExtendedDesktopSize,
        ExtendedClipboard,
        ArdDisplayInfo,
        ArdDisplayInfo2,
        ArdCursorImageAlpha,
        ArdCursorPosition,
        DesktopSize,
        ContinuousUpdates,
        Fence,
        DesktopName,
        LastRect,
        JpegHigh,
        JpegLow,
        VmrcServerCaps,
        VmrcCacheUpdate,
        VmrcStampUpdate,
        VmrcKeyRepeatInfo,
        VmrcCursorPosition,
        VmrcLedState,
        VmrcCursorUpdate,
        VmrcCursorState,
    }
}
