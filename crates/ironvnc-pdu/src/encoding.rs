//! Pixel data in a specific encoding to send after a FramebufferUpdate message
//!
//! Note that more exotic encodings (those not found in RFC6143) should go into a separate crate

use core::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::pixel_format::PixelFormat;
use crate::vec::VncSlice;
use crate::Error;

/// ID number of the encoding or pseudo-encoding in which pixel data can be sent by the server.
///
/// [Encodings](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#encodings)
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(transparent)]
pub struct EncodingId(i32);

impl EncodingId {
    /// Size of an encoding ID number when encoded using a 32-bit signed integer
    pub const S32_LENGTH: usize = core::mem::size_of::<i32>();

    // -- Encodings (actually updating the framebuffer) -- //

    /// Raw Encoding
    pub const RAW: Self = Self(0);
    /// CopyRect Encoding
    pub const COPY_RECT: Self = Self(1);
    /// RRE Encoding
    pub const RRE: Self = Self(2);
    /// CoRRE Encoding
    pub const CO_RRE: Self = Self(4);
    /// Hextile Encoding
    pub const HEXTILE: Self = Self(5);
    /// zlib Encoding
    pub const ZLIB: Self = Self(6);
    /// Tight Encoding
    pub const TIGHT: Self = Self(7);
    /// zlibhex Encoding
    pub const ZLIBHEX: Self = Self(8);
    /// ZRLE Encoding
    pub const ZRLE: Self = Self(16);
    /// JPEG Encoding
    pub const JPEG: Self = Self(21);
    /// Open H.264 Encoding
    pub const OPEN_H264: Self = Self(50);
    /// Tight PNG Encoding
    pub const TIGHT_PNG: Self = Self(-260);
    /// Apple Inc. ARD MVS Encoding (reversed by us)
    pub const ARD_MVS: Self = Self(1011);

    // -- Pseudo-encodings (for additional capabilities) -- //

    /// DesktopSize Pseudo-encoding
    pub const DESKTOP_SIZE: Self = Self(-223);
    /// LastRect Pseudo-encoding
    pub const LAST_RECT: Self = Self(-224);
    /// Cursor Pseudo-encoding
    pub const CURSOR: Self = Self(-239);
    /// X Cursor Pseudo-encoding
    pub const X_CURSOR: Self = Self(-240);
    /// QEMU Pointer Motion Change Pseudo-encoding
    pub const QEMU_POINTER_MOTION_CHANGE: Self = Self(-257);
    /// QEMU Extended Key Event Pseudo-encoding
    pub const QEMU_EXTENDED_KEY_EVENT: Self = Self(-258);
    /// QEMU Audio Pseudo-encoding
    pub const QEMU_AUDIO: Self = Self(-259);
    /// QEMU LED State Pseudo-encoding
    pub const QEMU_LED_STATE: Self = Self(-261);
    /// gii Pseudo-encoding
    pub const GII: Self = Self(-305);
    /// DesktopName Pseudo-encoding
    pub const DESKTOP_NAME: Self = Self(-307);
    /// ExtendedDesktopSize Pseudo-encoding
    pub const EXTENDED_DESKTOP_SIZE: Self = Self(-308);
    /// xvp Pseudo-encoding
    pub const XVP: Self = Self(-309);
    /// Fence Pseudo-encoding
    pub const FENCE: Self = Self(-312);
    /// ContinuousUpdates Pseudo-encoding
    pub const CONTINUOUS_UPDATES: Self = Self(-313);
    /// Cursor With Alpha Pseudo-encoding
    pub const CURSOR_WITH_ALPHA: Self = Self(-314);
    /// VMware Cursor Pseudo-encoding
    pub const VMWARE_CURSOR: Self = Self(0x574d_5664u32 as i32);
    /// VMware Cursor State Pseudo-encoding
    pub const VMWARE_CURSOR_STATE: Self = Self(0x574d_5665u32 as i32);
    /// VMware Cursor Position Pseudo-encoding
    pub const VMWARE_CURSOR_POSITION: Self = Self(0x574d_5666u32 as i32);
    /// VMware Key Repeat Pseudo-encoding
    pub const VMWARE_KEY_REPEAT: Self = Self(0x574d_5667u32 as i32);
    /// VMware LED state Pseudo-encoding
    pub const VMWARE_LED_STATE: Self = Self(0x574d_5668u32 as i32);
    /// VMware Display Mode Change Pseudo-encoding
    pub const VMWARE_DISPLAY_MODE_CHANGE: Self = Self(0x574d_5669u32 as i32);
    /// VMware Virtual Machine State Pseudo-encoding
    pub const VMWARE_VIRTUAL_MACHINE_STATE: Self = Self(0x574d_566au32 as i32);
    /// Extended Clipboard Pseudo-encoding
    pub const EXTENDED_CLIPBOARD: Self = Self(0xc0a1_e5ceu32 as i32);
    /// Apple Inc. ARD Cursor Position Pseudo-encoding (reversed by us)
    pub const ARD_CURSOR_POSITION: Self = Self(1100);
    /// Apple Inc. ARD Display Info Pseudo-encoding (reversed by us)
    pub const ARD_DISPLAY_INFO_ID: Self = Self(1101);
    /// Apple Inc. ARD Cursor Image Alpha Pseudo-encoding (reversed by us)
    pub const ARD_CURSOR_IMAGE_ALPHA: Self = Self(1104);
    /// Apple Inc. ARD Display Info 2 Pseudo-encoding (reversed by us)
    pub const ARD_DISPLAY_INFO_ID_2: Self = Self(1105);

    // -- Other registered encodings -- //

    /// Ultra
    pub const ULTRA: Self = Self(9);
    /// Ultra2
    pub const ULTRA_2: Self = Self(10);
    /// TRLE
    pub const TRLE: Self = Self(15);
    /// Hitachi ZYWRLE
    pub const HITACHI_ZYWRLE: Self = Self(17);
    /// H.264
    pub const H_264: Self = Self(20);
    /// JRLE
    pub const JRLE: Self = Self(22);
    /// PointerPos
    pub const POINTER_POS: Self = Self(-225);
    /// popa
    pub const POPA: Self = Self(-306);
    /// OLIVE Call Control
    pub const OLIVE_CALL_CONTROL: Self = Self(-310);
    /// ClientRedirect
    pub const CLIENT_REDIRECT: Self = Self(-311);
    /// VA H.264
    pub const VA_H_264: Self = Self(0x48323634u32 as i32);
    /// PluginStreaming
    pub const PLUGIN_STREAMING: Self = Self(0xc0a1e5cfu32 as i32);
    /// KeyboardLedState
    pub const KEYBOARD_LED_STATE: Self = Self(0xfffe0000u32 as i32);
    /// SupportedMessages
    pub const SUPPORTED_MESSAGES: Self = Self(0xfffe0001u32 as i32);
    /// SupportedEncodings
    pub const SUPPORTED_ENCODINGS: Self = Self(0xfffe0002u32 as i32);
    /// ServerIdentity
    pub const SERVER_IDENTITY: Self = Self(0xfffe0003u32 as i32);
    /// Cache
    pub const CACHE: Self = Self(0xffff0000u32 as i32);
    /// CacheEnable
    pub const CACHE_ENABLE: Self = Self(0xffff0001u32 as i32);
    /// XOR zlib
    pub const XOR_ZLIB: Self = Self(0xffff0002u32 as i32);
    /// XORMonoRect zlib
    pub const XOR_MONO_RECT_ZLIB: Self = Self(0xffff0003u32 as i32);
    /// XORMultiColor zlib
    pub const XOR_MULTI_COLOR_ZLIB: Self = Self(0xffff0004u32 as i32);
    /// SolidColor
    pub const SOLID_COLOR: Self = Self(0xffff0005u32 as i32);
    /// XOREnable
    pub const XOR_ENABLE: Self = Self(0xffff0006u32 as i32);
    /// CacheZip
    pub const CACHE_ZIP: Self = Self(0xffff0007u32 as i32);
    /// SolMonoZip
    pub const SOL_MONO_ZIP: Self = Self(0xffff0008u32 as i32);
    /// UltraZip
    pub const ULTRA_ZIP: Self = Self(0xffff0009u32 as i32);
    /// ServerState
    pub const SERVER_STATE: Self = Self(0xffff8000u32 as i32);
    /// EnableKeepAlive
    pub const ENABLE_KEEP_ALIVE: Self = Self(0xffff8001u32 as i32);
    /// FTProtocolVersion
    pub const FT_PROTOCOL_VERSION: Self = Self(0xffff8002u32 as i32);
    /// Session
    pub const SESSION: Self = Self(0xffff8003u32 as i32);

    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::RAW => Some("RAW"),
            Self::COPY_RECT => Some("COPY_RECT"),
            Self::RRE => Some("RRE"),
            Self::CO_RRE => Some("CO_RRE"),
            Self::HEXTILE => Some("HEXTILE"),
            Self::ZLIB => Some("ZLIB"),
            Self::TIGHT => Some("TIGHT"),
            Self::ZLIBHEX => Some("ZLIBHEX"),
            Self::ZRLE => Some("ZRLE"),
            Self::JPEG => Some("JPEG"),
            Self::OPEN_H264 => Some("OPEN_H264"),
            Self::TIGHT_PNG => Some("TIGHT_PNG"),
            Self::ARD_MVS => Some("ARD_MVS"),
            Self::DESKTOP_SIZE => Some("DESKTOP_SIZE"),
            Self::LAST_RECT => Some("LAST_RECT"),
            Self::CURSOR => Some("CURSOR"),
            Self::X_CURSOR => Some("X_CURSOR"),
            Self::QEMU_POINTER_MOTION_CHANGE => Some("QEMU_POINTER_MOTION_CHANGE"),
            Self::QEMU_EXTENDED_KEY_EVENT => Some("QEMU_EXTENDED_KEY_EVENT"),
            Self::QEMU_AUDIO => Some("QEMU_AUDIO"),
            Self::QEMU_LED_STATE => Some("QEMU_LED_STATE"),
            Self::GII => Some("GII"),
            Self::DESKTOP_NAME => Some("DESKTOP_NAME"),
            Self::EXTENDED_DESKTOP_SIZE => Some("EXTENDED_DESKTOP_SIZE"),
            Self::XVP => Some("XVP"),
            Self::FENCE => Some("FENCE"),
            Self::CONTINUOUS_UPDATES => Some("CONTINUOUS_UPDATES"),
            Self::CURSOR_WITH_ALPHA => Some("CURSOR_WITH_ALPHA"),
            Self::VMWARE_CURSOR => Some("VMWARE_CURSOR"),
            Self::VMWARE_CURSOR_STATE => Some("VMWARE_CURSOR_STATE"),
            Self::VMWARE_CURSOR_POSITION => Some("VMWARE_CURSOR_POSITION"),
            Self::VMWARE_KEY_REPEAT => Some("VMWARE_KEY_REPEAT"),
            Self::VMWARE_LED_STATE => Some("VMWARE_LED_STATE"),
            Self::VMWARE_DISPLAY_MODE_CHANGE => Some("VMWARE_DISPLAY_MODE_CHANGE"),
            Self::VMWARE_VIRTUAL_MACHINE_STATE => Some("VMWARE_VIRTUAL_MACHINE_STATE"),
            Self::EXTENDED_CLIPBOARD => Some("EXTENDED_CLIPBOARD"),
            Self::ARD_CURSOR_POSITION => Some("ARD_CURSOR_POSITION"),
            Self::ARD_DISPLAY_INFO_ID => Some("ARD_DISPLAY_INFO_ID"),
            Self::ARD_CURSOR_IMAGE_ALPHA => Some("ARD_CURSOR_IMAGE_ALPHA"),
            Self::ARD_DISPLAY_INFO_ID_2 => Some("ARD_DISPLAY_INFO_ID_2"),
            Self::ULTRA => Some("ULTRA"),
            Self::ULTRA_2 => Some("ULTRA_2"),
            Self::TRLE => Some("TRLE"),
            Self::HITACHI_ZYWRLE => Some("HITACHI_ZYWRLE"),
            Self::H_264 => Some("H_264"),
            Self::JRLE => Some("JRLE"),
            Self::POINTER_POS => Some("POINTER_POS"),
            Self::POPA => Some("POPA"),
            Self::OLIVE_CALL_CONTROL => Some("OLIVE_CALL_CONTROL"),
            Self::CLIENT_REDIRECT => Some("CLIENT_REDIRECT"),
            Self::VA_H_264 => Some("VA_H_264"),
            Self::PLUGIN_STREAMING => Some("PLUGIN_STREAMING"),
            Self::KEYBOARD_LED_STATE => Some("KEYBOARD_LED_STATE"),
            Self::SUPPORTED_MESSAGES => Some("SUPPORTED_MESSAGES"),
            Self::SUPPORTED_ENCODINGS => Some("SUPPORTED_ENCODINGS"),
            Self::SERVER_IDENTITY => Some("SERVER_IDENTITY"),
            Self::CACHE => Some("CACHE"),
            Self::CACHE_ENABLE => Some("CACHE_ENABLE"),
            Self::XOR_ZLIB => Some("XOR_ZLIB"),
            Self::XOR_MONO_RECT_ZLIB => Some("XOR_MONO_RECT_ZLIB"),
            Self::XOR_MULTI_COLOR_ZLIB => Some("XOR_MULTI_COLOR_ZLIB"),
            Self::SOLID_COLOR => Some("SOLID_COLOR"),
            Self::XOR_ENABLE => Some("XOR_ENABLE"),
            Self::CACHE_ZIP => Some("CACHE_ZIP"),
            Self::SOL_MONO_ZIP => Some("SOL_MONO_ZIP"),
            Self::ULTRA_ZIP => Some("ULTRA_ZIP"),
            Self::SERVER_STATE => Some("SERVER_STATE"),
            Self::ENABLE_KEEP_ALIVE => Some("ENABLE_KEEP_ALIVE"),
            Self::FT_PROTOCOL_VERSION => Some("FT_PROTOCOL_VERSION"),
            Self(1024..=1099) => Some("REALVNC"),
            Self(1000..=1002 | 1100..=1105) => Some("ARD"),
            Self(-246..=-241 | -238..=-226 | -218..=-33 | -22..=-1) => Some("TIGHT_OPTIONS"),
            Self(-222..=-219) => Some("HISTORICAL_LIB_VNC_SERVER"),
            Self(-272..=-262) => Some("QEMU"),
            Self(-304..=-273 | 0x574d5600..=0x574d56ff) => Some("VMWARE"),
            Self(-528..=-523) => Some("CAR_CONNECTIVITY"),
            Self(-32..=-23) => Some("JPEG_QUALITY_LEVEL_PSEUDO_ENCODING"),
            Self(-256..=-247) => Some("COMPRESSION_LEVEL_PSEUDO_ENCODING"),
            Self(-512..=-412) => Some("JPEG_FINE_GRAINED_QUALITY_LEVEL_PSEUDO_ENCODING"),
            Self(-768..=-763) => Some("JPEG_SUB_SAMPLING_LEVEL_PSEUDO_ENCODING"),
            _ => None,
        }
    }
}

impl From<i32> for EncodingId {
    fn from(value: i32) -> Self {
        Self(value)
    }
}

impl From<EncodingId> for i32 {
    fn from(value: EncodingId) -> Self {
        value.0
    }
}

impl From<&EncodingId> for i32 {
    fn from(value: &EncodingId) -> Self {
        value.0
    }
}

// begin-no-coverage //
impl fmt::Debug for EncodingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        <Self as fmt::Display>::fmt(self, f)
    }
}

impl fmt::Display for EncodingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{{{:04}}}", self.name().unwrap_or("OTHER"), self.0)
    }
}
// end-no-coverage //

pub trait Encoding {
    const ID: EncodingId;

    const IS_PSEUDO: bool;

    /// Length of the tag associated to the encoding type.
    ///
    /// In this context, a tag is a fixed-size data structure containing
    /// supplementary data along the compressed payload.
    /// For instance, the [zlib encoding] has a `length` field, that we call the tag,
    /// which is used to find the length of the `zlibData` array, the payload.
    ///
    /// [zlib encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#766zlib-encoding
    const TAG_LENGTH: usize;

    /// Writes the data for this encoding, including the tag.
    // NOTE(@CBenoit): this doesn’t really cover all needs for every encodings. We’ll refactor as necessity arises.
    // NOTE(@CBenoit): Also, should we refactor this to `write_tag`? Writing the effective payload is typically not
    // very relevant for this function (`dst.write_slice(…)`).
    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error>;

    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<usize, Error>;

    /// Unpacks the "effective" payload, using the additional information part of the [`Rectangle`].
    ///
    /// The additional information includes:
    ///
    /// - `pixel_format`: Negotiated [`PixelFormat`] structure
    /// - `width`: Width of the associated rectangle
    /// - `height`: Height of the associated rectangle
    ///
    /// For example, Raw encoding needs all bytes_per_pixel, width, and height.
    ///
    /// Note that we call the effective payload the part of the pixel data which is not the tag / header.
    /// E.g.: for the Zlib encoding, it would be the actual zlib-compressed payload.
    fn unpack_payload<'de>(
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error> {
        let data_len = Self::find_data_length(src, pixel_format, rect_width, rect_height)?;
        ensure_size!(name: Self::ID.name().unwrap_or("Encoding::unpack_payload"), in: src, size: data_len);
        Ok(&src[Self::TAG_LENGTH..data_len])
    }
}

/// Strongly typed encoding type
///
/// Unlike [`EncodingSet`], the type implementing this trait, in itself, should represent a specific
/// subset of [`EncodigId`].
pub trait EncodingType {
    // HACK: workaround E0210 for `impl<T: Encoding + Default> TryFrom<EncodingId> for T`
    // In the past, we used the `TryFrom<EncodingId, Error = crate::Error>` trait bound, but it’s
    // just more convenient like this.
    fn from_encoding_id(id: EncodingId) -> Result<Self, Error>
    where
        Self: Sized;

    fn is_pseudo(&self) -> bool;

    fn write_data(&self, dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error>;

    fn find_data_length(
        &self,
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<usize, Error>;

    fn tag_length(&self) -> usize;

    fn encoding_id(&self) -> EncodingId;

    fn unpack_payload<'de>(
        &self,
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error> {
        let data_len = self.find_data_length(src, pixel_format, rect_width, rect_height)?;
        let tag_length = self.tag_length();
        ensure_size!(name: self.encoding_id().name().unwrap_or("EncodingType::unpack_payload"), in: src, size: data_len);
        Ok(&src[tag_length..data_len])
    }
}

// `Encoding`s themselves can be used like an `EncodingType` as well (for convenience)
impl<T: ?Sized + Encoding + Default> EncodingType for T {
    fn from_encoding_id(id: EncodingId) -> Result<Self, Error>
    where
        Self: Sized,
    {
        if T::ID == id {
            Ok(T::default())
        } else {
            Err(Error::Other {
                context: crate::ErrorContext::new("unsupported encoding type"),
            })
        }
    }

    fn is_pseudo(&self) -> bool {
        T::IS_PSEUDO
    }

    fn write_data(&self, dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        T::write_data(dst, data)
    }

    fn find_data_length(
        &self,
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<usize, Error> {
        T::find_data_length(bytes, pixel_format, rect_width, rect_height)
    }

    fn tag_length(&self) -> usize {
        T::TAG_LENGTH
    }

    fn encoding_id(&self) -> EncodingId {
        T::ID
    }

    fn unpack_payload<'de>(
        &self,
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error> {
        T::unpack_payload(src, pixel_format, rect_width, rect_height)
    }
}

pub trait EncodingSet {
    fn values(&self) -> &[EncodingId];

    fn find_data_length(
        &self,
        id: EncodingId,
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<usize, Error>;

    fn unpack_payload<'de>(
        &self,
        id: EncodingId,
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error>;

    fn tag_length(&self, id: EncodingId) -> Result<usize, Error>;

    fn contains(&self, id: EncodingId) -> bool {
        self.values().contains(&id)
    }
}

// An `Encoding` is also an `EncodingSet` containing itself (for convenience)
impl<T: ?Sized + Encoding + Default> EncodingSet for T {
    fn values(&self) -> &[EncodingId] {
        &[T::ID]
    }

    fn find_data_length(
        &self,
        id: EncodingId,
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<usize, Error> {
        if id == T::ID {
            T::find_data_length(bytes, pixel_format, rect_width, rect_height)
        } else {
            Err(Error::Other {
                context: crate::ErrorContext::new("unknown encoding type"),
            })
        }
    }

    fn unpack_payload<'de>(
        &self,
        id: EncodingId,
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error> {
        if id == T::ID {
            T::unpack_payload(src, pixel_format, rect_width, rect_height)
        } else {
            Err(Error::Other {
                context: crate::ErrorContext::new("unknown encoding type"),
            })
        }
    }

    fn tag_length(&self, id: EncodingId) -> Result<usize, Error> {
        if id == T::ID {
            Ok(T::TAG_LENGTH)
        } else {
            Err(Error::Other {
                context: crate::ErrorContext::new("unknown encoding type"),
            })
        }
    }
}

/// The simplest encoding type: raw pixel data.
///
/// In this case the data consists of width * height
/// pixel values (where width and height are the width and height of the rectangle). The values simply
/// represent each pixel in left-to-right scanline order. All RFB clients must be able to cope with
/// pixel data in this raw encoding, and RFB servers should only produce raw encoding unless the client
/// specifically asks for some other encoding type.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Raw;

impl Encoding for Raw {
    const ID: EncodingId = EncodingId::RAW;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        _: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<usize, Error> {
        let width = usize::from(rect_width);
        let height = usize::from(rect_height);
        let bytes_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());
        let len = width * height * bytes_per_pixel;
        Ok(len)
    }
}

// FIXME(@CBenoit): Zlib encoding is not part of RFC 6143. Move to ironvnc-rfbext-pdu crate
/// The zlib encoding uses [zlib] to compress rectangles according to the [`Raw`] Encoding.
///
/// A single zlib "stream" object is used for a given RFB connection, so that zlib rectangles must
/// be encoded and decoded strictly in order.
///
/// [zlib]: http://zlib.net
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Zlib;

impl Encoding for Zlib {
    const ID: EncodingId = EncodingId::ZLIB;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 4 /* length */;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "Zlib encoding", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        ensure_size!(name: "Zlib encoding", in: bytes, size: Self::TAG_LENGTH);

        // TODO(@CBenoit): use `split_array_ref` when stabilized: https://github.com/rust-lang/rust/issues/90091
        // Alternatively, `split_first_chunk`: https://github.com/rust-lang/rust/pull/117561
        let tag: [u8; Self::TAG_LENGTH] = bytes[..Self::TAG_LENGTH].try_into().unwrap();

        // The tag only contains the length of the payload.
        let len: usize = cast_length!(u32::from_be_bytes(tag), "Zlib encoding", "length")?;

        Ok(Self::TAG_LENGTH + len)
    }
}

/// [Cursor Pseudo-encoding][spec].
///
/// A client which requests the Cursor pseudo-encoding is declaring that it is capable of drawing
/// a mouse cursor locally.
/// This can significantly improve perceived performance over slow links.
///
/// [spec]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Cursor;

impl Encoding for Cursor {
    const ID: EncodingId = EncodingId::CURSOR;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        _: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<usize, Error> {
        let width = usize::from(rect_width);
        let height = usize::from(rect_height);
        let byte_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

        let pixels_size = width * height * byte_per_pixel;
        let bitmask_size = ((width + 7) / 8) * height;

        let size = pixels_size + bitmask_size;

        Ok(size)
    }
}

define_encoding_set! {
    /// Encoding set defined in RFC 6143
    ///
    /// This is provided for convenience, but in most cases you probably want to define your
    /// own set of supported encodings using the [`define_encoding_set`] macro (or manually implementing
    /// [`EncodingSet`]/[`EncodingType`] on your own types).
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct Rfc6143EncodingSet => enum Rfc6143Encoding {
        Raw,
        Zlib,
        Cursor,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RectangleHeader {
    pub x_position: u16,
    pub y_position: u16,
    pub width: u16,
    pub height: u16,
    pub encoding_type: EncodingId,
}

impl RectangleHeader {
    pub const LENGTH: usize =
        2 /* x position */ + 2 /* y position */ + 2 /* width */ + 2 /* height */ + EncodingId::S32_LENGTH /* encoding-type */;

    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(self.x_position);
        dst.write_u16(self.y_position);
        dst.write_u16(self.width);
        dst.write_u16(self.height);
        dst.write_i32(i32::from(self.encoding_type));

        Ok(())
    }

    pub fn read(src: &mut ReadCursor) -> Result<Self, Error> {
        ensure_size!(name: "RectangleHeader", in: src, size: Self::LENGTH);

        let x_position = src.read_u16();
        let y_position = src.read_u16();
        let width = src.read_u16();
        let height = src.read_u16();
        let encoding_type = EncodingId::from(src.read_i32());

        Ok(Self {
            x_position,
            y_position,
            width,
            height,
            encoding_type,
        })
    }
}

#[cfg(feature = "arbitrary")]
impl arbitrary::Arbitrary<'_> for RectangleHeader {
    fn arbitrary(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<Self> {
        let x_position = u.int_in_range(0..=2048)?;
        let y_position = u.int_in_range(0..=2048)?;
        let width = u.int_in_range(0..=64)?;
        let height = u.int_in_range(0..=64)?;
        let encoding_type = u.arbitrary()?;

        Ok(Self {
            x_position,
            y_position,
            width,
            height,
            encoding_type,
        })
    }
}

#[cfg(feature = "arbitrary")]
impl crate::ArbitraryWithContext<'_> for RectangleHeader {
    type Context<'ctx> = &'ctx dyn EncodingSet;

    fn arbitrary_with_context<'ctx>(
        u: &mut arbitrary::Unstructured<'_>,
        encoding_set: Self::Context<'ctx>,
    ) -> arbitrary::Result<Self> {
        let x_position = u.int_in_range(0..=2048)?;
        let y_position = u.int_in_range(0..=2048)?;
        let width = u.int_in_range(0..=64)?;
        let height = u.int_in_range(0..=64)?;
        let encoding_type = *u.choose(encoding_set.values())?;

        Ok(Self {
            x_position,
            y_position,
            width,
            height,
            encoding_type,
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Rectangle<'data> {
    pub header: RectangleHeader,
    pub encoding_data: VncSlice<'data>,
}

// The main motivation for this manual `Debug` implementation is to not print the `encoding_data` field.
// Rationale: it’s expected to be quite big and not super readable.
// We also flatten the header, since that’s the only relevant information.
impl fmt::Debug for Rectangle<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rectangle")
            .field("x_position", &self.header.x_position)
            .field("y_position", &self.header.y_position)
            .field("width", &self.header.width)
            .field("height", &self.header.height)
            .field("encoding_type", &self.header.encoding_type)
            .finish_non_exhaustive()
    }
}

pub type OwnedRectangle = Rectangle<'static>;

impl<'data> Rectangle<'data> {
    /// # Note on performance
    ///
    /// Writing a rectangle using this method is generally not optimal.
    /// You should use `RectangleHeader` and write the pixel data in-place.
    /// The main motivation for this method is symmetry and testing convenience.
    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.header.write(dst)?;
        dst.write_slice(&self.encoding_data);
        Ok(())
    }

    pub fn length(&self) -> usize {
        RectangleHeader::LENGTH + self.encoding_data.len()
    }

    pub fn read(
        src: &mut ReadCursor<'data>,
        encoding_set: &dyn EncodingSet,
        pixel_format: &PixelFormat,
    ) -> Result<Self, Error> {
        let header = RectangleHeader::read(src)?;

        let encoding_data_length = encoding_set.find_data_length(
            header.encoding_type,
            src.remaining(),
            pixel_format,
            header.width,
            header.height,
        )?;
        let encoding_data = src.read_slice(encoding_data_length);

        Ok(Self {
            header,
            encoding_data: VncSlice::from_slice(encoding_data),
        })
    }

    pub fn find_length(
        bytes: &[u8],
        encoding_set: &dyn EncodingSet,
        pixel_format: &PixelFormat,
    ) -> Result<usize, Error> {
        let mut src = ReadCursor::new(bytes);

        let header = RectangleHeader::read(&mut src)?;

        let encoding_data_length = encoding_set.find_data_length(
            header.encoding_type,
            src.remaining(),
            pixel_format,
            header.width,
            header.height,
        )?;

        Ok(RectangleHeader::LENGTH + encoding_data_length)
    }

    pub fn into_owned(self) -> OwnedRectangle {
        Rectangle {
            header: self.header,
            encoding_data: self.encoding_data.into_owned(),
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'data> crate::ArbitraryWithContext<'data> for Rectangle<'data> {
    type Context<'ctx> = (&'ctx dyn EncodingSet, PixelFormat);

    fn arbitrary_with_context<'ctx>(
        u: &mut arbitrary::Unstructured<'data>,
        ctx: Self::Context<'ctx>,
    ) -> arbitrary::Result<Self> {
        let header = RectangleHeader::arbitrary_with_context(u, ctx.0)?;

        // Generate enough bytes for a tag
        let tag_length = ctx.0.tag_length(header.encoding_type).expect("a known encoding type");
        let mut encoding_data = u.bytes(tag_length)?.to_vec();
        match ctx.0.find_data_length(
            header.encoding_type,
            &encoding_data,
            &ctx.1,
            header.width,
            header.height,
        ) {
            // Generate remaining payload
            Ok(length) => encoding_data.extend_from_slice(u.bytes(length - tag_length)?),
            // Tell the fuzzer the format was incorrect
            Err(_) => return Err(arbitrary::Error::IncorrectFormat),
        }

        Ok(Self {
            header,
            encoding_data: VncSlice::from_bytes(encoding_data),
        })
    }
}

/// Computes the exact required length for the encoding data of this rectangle
pub fn required_data_length_for_rectangle(
    encoding_set: &dyn EncodingSet,
    rectangle: &Rectangle<'_>,
    pixel_format: &PixelFormat,
) -> Result<usize, Error> {
    encoding_set.find_data_length(
        rectangle.header.encoding_type,
        &rectangle.encoding_data,
        pixel_format,
        rectangle.header.width,
        rectangle.header.height,
    )
}

/// Returns whether the rectangle payload has a correct length (required == actual)
pub fn data_length_is_valid_for_rectangle(
    encoding_set: &dyn EncodingSet,
    rectangle: &Rectangle<'_>,
    pixel_format: &PixelFormat,
) -> bool {
    matches!(required_data_length_for_rectangle(encoding_set, rectangle, pixel_format), Ok(length) if length == rectangle.encoding_data.len())
}

/// Helper for the [Cursor pseudo-encoding].
///
/// The pseudo-rectangle's x-position and y-position indicate the hotspot of
/// the cursor, and width and height indicate the width and height of the cursor in pixels.
///
/// [Cursor pseudo-encoding]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct CursorImage<'data> {
    data: &'data [u8],
    bitmask_pos: usize,
}

impl<'a> CursorImage<'a> {
    pub fn pixels(&self) -> &[u8] {
        &self.data[0..self.bitmask_pos]
    }

    pub fn bitmask(&self) -> &[u8] {
        &self.data[self.bitmask_pos..]
    }
}

impl<'de> CursorImage<'de> {
    pub fn decode(
        src: &mut ReadCursor<'de>,
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Self, Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#cursor-pseudo-encoding
        // The data consists of width * height pixel values followed by a bitmask.
        // The bitmask consists of left-to-right, top-to-bottom scanlines, where each scanline is padded to
        // a whole number of bytes floor((width + 7) / 8).

        let width = usize::from(rect_width);
        let height = usize::from(rect_height);
        let byte_per_pixel = usize::from(pixel_format.bits_per_pixel.bytes_per_pixel());

        let pixels_size = width * height * byte_per_pixel;
        let bitmask_size = ((width + 7) / 8) * height;

        let size = pixels_size + bitmask_size;

        ensure_size!(name: "CursorImage", in: src, size: size);
        let data = src.read_slice(size);

        Ok(Self {
            data,
            bitmask_pos: pixels_size,
        })
    }
}

// FIXME(@CBenoit): move to ironvnc-rfbext-pdu
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtendedClipboard;

impl Encoding for ExtendedClipboard {
    const ID: EncodingId = EncodingId::EXTENDED_CLIPBOARD;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        Ok(0)
    }
}

// FIXME(@CBenoit): move to ironvnc-rfbext-pdu
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtendedDesktopSize;

impl Encoding for ExtendedDesktopSize {
    const ID: EncodingId = EncodingId::EXTENDED_DESKTOP_SIZE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        <crate::screen::ExtendedDesktopSize as crate::Pdu>::find_frame_length(bytes)
    }
}
