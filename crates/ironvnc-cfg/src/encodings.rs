#[cfg(target_arch = "wasm32")]
use alloc::collections::BTreeSet as Set;
use core::str::FromStr;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashSet as Set;

use anyhow::bail;
use ironard_avc_pdu::ArdAvc;
use ironard_pdu::{
    ArdCursorImageAlpha, ArdCursorPosition, ArdDisplayInfo, ArdDisplayInfo2, ArdMvs, Zlib16Gray, ZlibHalftone,
    ZlibThousands,
};
use ironvnc_core::{EncodingId, define_encoding_set};
use ironvnc_rfbext_pdu::continuous_updates::ContinuousUpdates;
use ironvnc_rfbext_pdu::copy_rect::CopyRect;
use ironvnc_rfbext_pdu::desktop_name::DesktopName;
use ironvnc_rfbext_pdu::encoding::{
    CoRre, CompressionLevel6, ExtendedClipboard, Hextile, JpegQualityLevel0, JpegQualityLevel1, JpegQualityLevel2,
    JpegQualityLevel3, JpegQualityLevel4, JpegQualityLevel5, JpegQualityLevel6, JpegQualityLevel7, JpegQualityLevel8,
    JpegQualityLevel9, Rre, Tight, TightPng, Zlib, Zrle,
};
use ironvnc_rfbext_pdu::fence::Fence;
use ironvnc_rfbext_pdu::last_rect::LastRect;
use ironvnc_rfbext_pdu::screen::{DesktopSize, ExtendedDesktopSize};
use ironvnc_rfc6143_pdu::encoding::{Cursor, Raw};
use ironvnc_vmware_pdu::server_messages::{
    VmrcCacheUpdate, VmrcCursorPosition, VmrcCursorState, VmrcCursorUpdate, VmrcKeyRepeatInfo, VmrcLedState,
    VmrcServerCaps, VmrcStampUpdate,
};

define_encoding_set! {
    /// Encoding set supported by IronVNC
    pub struct IronEncodingSet => enum IronEncoding {
        // -- Encodings -- //
        // The order in which we specify them is used as a hint to the server for the client preference.
        CopyRect,
        Tight,
        TightPng,
        Hextile,
        Zrle,
        ArdAvc,
        ArdMvs,
        Zlib,
        ZlibThousands,
        Zlib16Gray,
        ZlibHalftone,
        CoRre,
        Rre,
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
        DesktopSize,
        ContinuousUpdates,
        Fence,
        DesktopName,
        LastRect,
        VmrcServerCaps,
        VmrcCacheUpdate,
        VmrcStampUpdate,
        VmrcKeyRepeatInfo,
        VmrcCursorPosition,
        VmrcLedState,
        VmrcCursorUpdate,
        VmrcCursorState,
        JpegQualityLevel0,
        JpegQualityLevel1,
        JpegQualityLevel2,
        JpegQualityLevel3,
        JpegQualityLevel4,
        JpegQualityLevel5,
        JpegQualityLevel6,
        JpegQualityLevel7,
        JpegQualityLevel8,
        JpegQualityLevel9,
        // Advertise a mid-range zlib/Tight compression preference (matches RoyalVNC default).
        CompressionLevel6,
    }
}

#[derive(Clone)]
pub struct EnabledEncodings(pub Set<EncodingId>);

impl Default for EnabledEncodings {
    fn default() -> Self {
        EnabledEncodings(Set::from([EncodingId::RAW, EncodingId::ZLIB]))
    }
}

impl core::fmt::Display for EnabledEncodings {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut names = self
            .0
            .iter()
            .map(|encoding| encoding.name().expect("no unknown encoding"));

        if let Some(first) = names.next() {
            write!(f, "{first}")?;
            names.try_for_each(|name| write!(f, ",{name}"))?;
        } else {
            write!(f, "(empty)")?;
        }

        Ok(())
    }
}

impl core::fmt::Debug for EnabledEncodings {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{{{self}}}")
    }
}

impl FromStr for EnabledEncodings {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let set = s
            .split(',')
            .filter(|name| !name.is_empty())
            .map(|name| name.parse::<GenuineEncoding>().map(EncodingId::from))
            .collect::<Result<Set<_>, _>>()?;

        if set.is_empty() {
            bail!("at least one encoding should be specified");
        }

        Ok(EnabledEncodings(set))
    }
}

/// Genuine encoding supported by IronVNC.
///
/// "Genuine" in opposition to "Pseudo".
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum GenuineEncoding {
    Raw,
    Zlib,
    Mvs,
    Hextile,
    Tight,
    TightPng,
    ArdAvc,
    Zrle,
    Rre,
    CoRre,
}

impl FromStr for GenuineEncoding {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_ascii_lowercase().as_str() {
            "raw" => Ok(Self::Raw),
            "zlib" => Ok(Self::Zlib),
            "mvs" => Ok(Self::Mvs),
            "hextile" => Ok(Self::Hextile),
            "tight" => Ok(Self::Tight),
            "tight-png" => Ok(Self::TightPng),
            "ard-avc" => Ok(Self::ArdAvc),
            "zrle" => Ok(Self::Zrle),
            "rre" => Ok(Self::Rre),
            "corre" | "co-rre" | "co_rre" => Ok(Self::CoRre),
            other => Err(anyhow::format_err!("unknown encoding name: {other}")),
        }
    }
}

impl From<GenuineEncoding> for EncodingId {
    fn from(value: GenuineEncoding) -> Self {
        match value {
            GenuineEncoding::Raw => EncodingId::RAW,
            GenuineEncoding::Zlib => EncodingId::ZLIB,
            GenuineEncoding::Hextile => EncodingId::HEXTILE,
            GenuineEncoding::Mvs => EncodingId::ARD_MVS,
            GenuineEncoding::Tight => EncodingId::TIGHT,
            GenuineEncoding::TightPng => EncodingId::TIGHT_PNG,
            GenuineEncoding::ArdAvc => EncodingId::ARD_AVC,
            GenuineEncoding::Zrle => EncodingId::ZRLE,
            GenuineEncoding::Rre => EncodingId::RRE,
            GenuineEncoding::CoRre => EncodingId::CO_RRE,
        }
    }
}

pub fn jpeg_quality_level_to_encoding_id(level: u8) -> anyhow::Result<EncodingId> {
    Ok(match level {
        0 => EncodingId::JPEG_QUALITY_LEVEL_0,
        1 => EncodingId::JPEG_QUALITY_LEVEL_1,
        2 => EncodingId::JPEG_QUALITY_LEVEL_2,
        3 => EncodingId::JPEG_QUALITY_LEVEL_3,
        4 => EncodingId::JPEG_QUALITY_LEVEL_4,
        5 => EncodingId::JPEG_QUALITY_LEVEL_5,
        6 => EncodingId::JPEG_QUALITY_LEVEL_6,
        7 => EncodingId::JPEG_QUALITY_LEVEL_7,
        8 => EncodingId::JPEG_QUALITY_LEVEL_8,
        9 => EncodingId::JPEG_QUALITY_LEVEL_9,
        _ => bail!("invalid JPEG quality level: {level}. The value must be between 0 and 9."),
    })
}
