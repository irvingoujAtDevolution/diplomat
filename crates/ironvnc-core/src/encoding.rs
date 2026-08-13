//! Pixel data in a specific encoding to send after a FramebufferUpdate message
//!
//! Note that more exotic encodings (those not found in RFC6143) should go into a separate crate

use core::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::pixel_format::PixelFormat;
use crate::vec::VncSlice;
use crate::{Error, FindLength};

/// ID number of the encoding or pseudo-encoding in which pixel data can be sent by the server.
///
/// [Encodings](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#encodings)
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[repr(transparent)]
pub struct EncodingId(i32);

#[expect(
    clippy::as_conversions,
    reason = "we want the IDs values to be specified the same we have them in the specification"
)]
impl EncodingId {
    /// Size of an encoding ID number when encoded using a 32-bit signed integer
    pub const S32_LENGTH: usize = size_of::<i32>();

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
    /// ZLIB HALFTONE Encoding
    pub const ZLIB_HALFTONE: Self = Self(1000);
    /// ZLIB HALFTONE Encoding
    pub const ZLIB_16GRAY: Self = Self(1001);
    /// ZLIB THOUSANDS Encoding
    pub const ZLIB_THOUSANDS: Self = Self(1002);
    /// ARD AVC Media Streaming Encoding
    pub const ARD_AVC: Self = Self(1010);
    /// ARD MVS Encoding
    pub const ARD_MVS: Self = Self(1011);

    // -- Pseudo-encodings (for additional capabilities) -- //
    /// JPEG Quality Level 0 encoding
    pub const JPEG_QUALITY_LEVEL_0: Self = Self(-32);
    /// JPEG Quality Level 1 encoding
    pub const JPEG_QUALITY_LEVEL_1: Self = Self(-31);
    /// JPEG Quality Level 2 encoding
    pub const JPEG_QUALITY_LEVEL_2: Self = Self(-30);
    /// JPEG Quality Level 3 encoding
    pub const JPEG_QUALITY_LEVEL_3: Self = Self(-29);
    /// JPEG Quality Level 4 encoding
    pub const JPEG_QUALITY_LEVEL_4: Self = Self(-28);
    /// JPEG Quality Level 5 encoding
    pub const JPEG_QUALITY_LEVEL_5: Self = Self(-27);
    /// JPEG Quality Level 6 encoding
    pub const JPEG_QUALITY_LEVEL_6: Self = Self(-26);
    /// JPEG Quality Level 7 encoding
    pub const JPEG_QUALITY_LEVEL_7: Self = Self(-25);
    /// JPEG Quality Level 8 encoding
    pub const JPEG_QUALITY_LEVEL_8: Self = Self(-24);
    /// JPEG Quality Level 9 encoding
    pub const JPEG_QUALITY_LEVEL_9: Self = Self(-23);
    /// Compression Level 0 pseudo-encoding
    pub const COMPRESSION_LEVEL_0: Self = Self(-256);
    /// Compression Level 1 pseudo-encoding
    pub const COMPRESSION_LEVEL_1: Self = Self(-255);
    /// Compression Level 2 pseudo-encoding
    pub const COMPRESSION_LEVEL_2: Self = Self(-254);
    /// Compression Level 3 pseudo-encoding
    pub const COMPRESSION_LEVEL_3: Self = Self(-253);
    /// Compression Level 4 pseudo-encoding
    pub const COMPRESSION_LEVEL_4: Self = Self(-252);
    /// Compression Level 5 pseudo-encoding
    pub const COMPRESSION_LEVEL_5: Self = Self(-251);
    /// Compression Level 6 pseudo-encoding
    pub const COMPRESSION_LEVEL_6: Self = Self(-250);
    /// Compression Level 7 pseudo-encoding
    pub const COMPRESSION_LEVEL_7: Self = Self(-249);
    /// Compression Level 8 pseudo-encoding
    pub const COMPRESSION_LEVEL_8: Self = Self(-248);
    /// Compression Level 9 pseudo-encoding
    pub const COMPRESSION_LEVEL_9: Self = Self(-247);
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
    /// VMware Virtual Server capabilities Pseudo-encoding
    pub const VMWARE_SERVER_CAPS: Self = Self(0x574d_567au32 as i32);
    /// VMware Virtual frame stamp Pseudo-encoding
    pub const VMWARE_FRAME_STAMP: Self = Self(0x574d_567cu32 as i32);
    /// VMware Virtual off screen copy rect Pseudo-encoding
    pub const VMWARE_OFF_SCREEN_COPY_RECT: Self = Self(0x574d_567eu32 as i32);
    /// VMware Virtual cache update Pseudo-encoding
    pub const VMWARE_UPDATE_CACHE: Self = Self(0x574d_567fu32 as i32);
    /// VMware Virtual topology change Pseudo-encoding
    pub const VMWARE_TOPOLOGY_CHANGE: Self = Self(0x574d_5680u32 as i32);
    /// VMware Virtual H.264 Multimon Pseudo-encoding
    pub const VMWARE_H264_MULTIMON: Self = Self(0x574d_5681u32 as i32);
    /// VMware Virtual server push 2 Pseudo-encoding
    pub const VMWARE_SERVER_PUSH_2: Self = Self(0x574d_567bu32 as i32);
    /// Extended Clipboard Pseudo-encoding
    pub const EXTENDED_CLIPBOARD: Self = Self(0xc0a1_e5ceu32 as i32);
    /// Apple Inc. ARD Cursor Position Pseudo-encoding (by reverse engineering)
    pub const ARD_CURSOR_POSITION: Self = Self(1100);
    /// Apple Inc. ARD Display Info Pseudo-encoding (by reverse engineering)
    pub const ARD_DISPLAY_INFO: Self = Self(1101);
    /// Apple Inc. ARD Server Encryption Pseudo-encoding (by reverse engineering)
    pub const ARD_SERVER_ENCRYPTION: Self = Self(1103);
    /// Apple Inc. ARD Cursor Image Alpha Pseudo-encoding (by reverse engineering)
    pub const ARD_CURSOR_IMAGE_ALPHA: Self = Self(1104);
    /// Apple Inc. ARD Display Info 2 Pseudo-encoding (by reverse engineering)
    pub const ARD_DISPLAY_INFO_2: Self = Self(1105);
    /// Apple Inc. Vendor Keysym Pseudo-encoding (by reverse engineering)
    pub const ARD_VENDOR_KEYSYM: Self = Self(1107); // TODO: Support this encoding
    /// Apple Inc. Keyboard Input Pseudo-encoding (by reverse engineering)
    pub const ARD_KEYBOARD_INPUT_SOURCE: Self = Self(1109); // TODO: Support this encoding
    /// Apple Inc. Device Info Pseudo-encoding (by reverse engineering)
    pub const ARD_DEVICE_INFO: Self = Self(1110); // TODO: Support this encoding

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

    /// Construct an [`EncodingId`] from an `i32` value.
    pub fn from_i32(value: i32) -> Self {
        Self(value)
    }

    /// Returns `i32` representation of an [`EncodingId`].
    pub fn as_i32(self) -> i32 {
        self.0
    }

    /// Returns `&'static str` representation of an [`EncodingId`] name if the encoding is known.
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
            Self::ZLIB_HALFTONE => Some("ZLIB_HALFTONE"),
            Self::ZLIB_16GRAY => Some("ZLIB_16GRAY"),
            Self::ZLIB_THOUSANDS => Some("ZLIB_THOUSANDS"),
            Self::ARD_AVC => Some("ARD_AVC"),
            Self::ARD_MVS => Some("ARD_MVS"),
            Self::JPEG_QUALITY_LEVEL_0 => Some("JPEG_QUALITY_LEVEL_0"),
            Self::JPEG_QUALITY_LEVEL_1 => Some("JPEG_QUALITY_LEVEL_1"),
            Self::JPEG_QUALITY_LEVEL_2 => Some("JPEG_QUALITY_LEVEL_2"),
            Self::JPEG_QUALITY_LEVEL_3 => Some("JPEG_QUALITY_LEVEL_3"),
            Self::JPEG_QUALITY_LEVEL_4 => Some("JPEG_QUALITY_LEVEL_4"),
            Self::JPEG_QUALITY_LEVEL_5 => Some("JPEG_QUALITY_LEVEL_5"),
            Self::JPEG_QUALITY_LEVEL_6 => Some("JPEG_QUALITY_LEVEL_6"),
            Self::JPEG_QUALITY_LEVEL_7 => Some("JPEG_QUALITY_LEVEL_7"),
            Self::JPEG_QUALITY_LEVEL_8 => Some("JPEG_QUALITY_LEVEL_8"),
            Self::JPEG_QUALITY_LEVEL_9 => Some("JPEG_QUALITY_LEVEL_9"),
            Self::COMPRESSION_LEVEL_0 => Some("COMPRESSION_LEVEL_0"),
            Self::COMPRESSION_LEVEL_1 => Some("COMPRESSION_LEVEL_1"),
            Self::COMPRESSION_LEVEL_2 => Some("COMPRESSION_LEVEL_2"),
            Self::COMPRESSION_LEVEL_3 => Some("COMPRESSION_LEVEL_3"),
            Self::COMPRESSION_LEVEL_4 => Some("COMPRESSION_LEVEL_4"),
            Self::COMPRESSION_LEVEL_5 => Some("COMPRESSION_LEVEL_5"),
            Self::COMPRESSION_LEVEL_6 => Some("COMPRESSION_LEVEL_6"),
            Self::COMPRESSION_LEVEL_7 => Some("COMPRESSION_LEVEL_7"),
            Self::COMPRESSION_LEVEL_8 => Some("COMPRESSION_LEVEL_8"),
            Self::COMPRESSION_LEVEL_9 => Some("COMPRESSION_LEVEL_9"),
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
            Self::VMWARE_SERVER_CAPS => Some("VMWARE_SERVER_CAPS"),
            Self::VMWARE_SERVER_PUSH_2 => Some("VMWARE_SERVER_PUSH_2"),
            Self::VMWARE_UPDATE_CACHE => Some("VMWARE_UPDATE_CACHE"),
            Self::VMWARE_TOPOLOGY_CHANGE => Some("VMWARE_TOPOLOGY_CHANGE"),
            Self::VMWARE_OFF_SCREEN_COPY_RECT => Some("VMWARE_OFF_SCREEN_COPY_RECT"),
            Self::VMWARE_FRAME_STAMP => Some("VMWARE_FRAME_STAMP"),
            Self::VMWARE_H264_MULTIMON => Some("VMWARE_H264_MULTIMON"),
            Self::EXTENDED_CLIPBOARD => Some("EXTENDED_CLIPBOARD"),
            Self::ARD_CURSOR_POSITION => Some("ARD_CURSOR_POSITION"),
            Self::ARD_DISPLAY_INFO => Some("ARD_DISPLAY_INFO"),
            Self::ARD_CURSOR_IMAGE_ALPHA => Some("ARD_CURSOR_IMAGE_ALPHA"),
            Self::ARD_DISPLAY_INFO_2 => Some("ARD_DISPLAY_INFO_2"),
            Self::ARD_VENDOR_KEYSYM => Some("ARD_VENDOR_KEYSYM"),
            Self::ARD_KEYBOARD_INPUT_SOURCE => Some("ARD_KEYBOARD_INPUT_SOURCE"),
            Self::ARD_DEVICE_INFO => Some("ARD_DEVICE_INFO"),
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
            Self(1100..=1105) => Some("ARD"),
            Self(-246..=-241 | -238..=-226 | -218..=-33 | -22..=-1) => Some("TIGHT_OPTIONS"),
            Self(-222..=-219) => Some("HISTORICAL_LIB_VNC_SERVER"),
            Self(-272..=-262) => Some("QEMU"),
            Self(-304..=-273 | 0x574d5600..=0x574d56ff) => Some("VMWARE"),
            Self(-528..=-523) => Some("CAR_CONNECTIVITY"),
            // COMPRESSION_LEVEL_0..=9 are matched by name above.
            Self(-512..=-412) => Some("JPEG_FINE_GRAINED_QUALITY_LEVEL_PSEUDO_ENCODING"),
            Self(-768..=-763) => Some("JPEG_SUB_SAMPLING_LEVEL_PSEUDO_ENCODING"),
            _ => None,
        }
    }
}

// begin-no-coverage //
impl From<i32> for EncodingId {
    fn from(value: i32) -> Self {
        Self::from_i32(value)
    }
}

impl From<EncodingId> for i32 {
    fn from(value: EncodingId) -> Self {
        value.as_i32()
    }
}

impl From<&EncodingId> for i32 {
    fn from(value: &EncodingId) -> Self {
        value.as_i32()
    }
}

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

/// Represents the Encoding type.
pub trait Encoding {
    /// ID number of the encoding.
    const ID: EncodingId;
    /// Whether this is a pseudo encoding.
    ///
    /// An update rectangle with a "pseudo-encoding" does not directly represent pixel data
    /// but instead allows the server to send arbitrary data to the client.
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
    /// # Errors
    ///
    /// Returns an error in case the tag can't be encoded.
    // NOTE(@CBenoit): this doesn’t really cover all needs for every encodings. We’ll refactor as necessity arises.
    // NOTE(@CBenoit): Also, should we refactor this to `write_tag`? Writing the effective payload is typically not
    // very relevant for this function (`dst.write_slice(…)`).
    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error>;

    /// Finds the length of data that is needed to decode the encoding.
    ///
    /// # Errors
    ///
    /// Returns an error in case it's not possible to find the length for [`Encoding`]
    /// (e.g., the message is not valid).
    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error>;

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
    ///
    /// # Errors
    ///
    /// An error is returned An error is returned if the provided data is not enough to determine
    /// the complete encoding length or does not include the entire encoding payload.
    fn unpack_payload<'de>(
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error> {
        let data_len =
            Self::find_data_length(src, pixel_format, rect_width, rect_height)?.ok_or(Error::NotEnoughBytes {
                name: "Rectangle payload",
                received: src.len(),
                expected: 0,
            })?;
        ensure_size!(name: Self::ID.name().unwrap_or("Encoding::unpack_payload"), in: src, size: data_len);
        Ok(&src[Self::TAG_LENGTH..data_len])
    }
}

/// Strongly typed encoding type
///
/// Unlike [`EncodingSet`], the type implementing this trait, in itself, should represent a specific
/// subset of [`EncodingId`].
pub trait EncodingType {
    // HACK: workaround E0210 for `impl<T: Encoding + Default> TryFrom<EncodingId> for T`
    // In the past, we used the `TryFrom<EncodingId, Error = crate::Error>` trait bound, but it’s
    // just more convenient like this.
    /// Gets [`EncodingType`] from [`EncodingId`].
    /// # Errors
    ///
    /// Returns an error if given [`EncodingId`] is not part of [`EncodingType`] subset of [`EncodingId`]'s.
    fn from_encoding_id(id: EncodingId) -> Result<Self, Error>
    where
        Self: Sized;

    /// Returns whether is pseudo encoding.
    fn is_pseudo(&self) -> bool;

    /// Writes the data for this encoding, including the tag.
    ///
    /// # Errors
    ///
    /// Returns an error in case the tag can't be encoded.
    fn write_data(&self, dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error>;

    /// Finds the length of a data that is needed to decode the encoding type.
    ///
    /// # Errors
    ///
    /// Returns an error in case it's not possible to find the length for the encoding type
    /// (e.g., the message is not valid).
    fn find_data_length(
        &self,
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error>;

    /// Returns the tag length of the Encoding.
    fn tag_length(&self) -> usize;

    /// Returns [`EncodingId`].
    fn encoding_id(&self) -> EncodingId;

    /// Returns the actual payload of Encoding without a tag.
    ///
    /// # Errors
    ///
    /// An error is returned if the provided data is not enough to determine
    /// the complete encoding length or does not include the entire encoding payload.
    fn unpack_payload<'de>(
        &self,
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error> {
        let data_len = self
            .find_data_length(src, pixel_format, rect_width, rect_height)?
            .ok_or(Error::NotEnoughBytes {
                name: "Rectangle payload",
                received: src.len(),
                expected: 0,
            })?;
        let tag_length = self.tag_length();
        ensure_size!(name: self.encoding_id().name().unwrap_or("EncodingType::unpack_payload"), in: src, size: data_len);
        Ok(&src[tag_length..data_len])
    }
}

// `Encoding`s themselves can be used like an `EncodingType` as well (for convenience)
impl<T: Encoding + Default> EncodingType for T {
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
    ) -> Result<Option<usize>, Error> {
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

/// Represents a set of encodings.
pub trait EncodingSet {
    /// Returns an array of its [`EncodingId`]'s.
    fn values(&self) -> &[EncodingId];

    /// Finds length of given data for the provided [`EncodingId`].
    ///
    /// # Errors
    ///
    /// Returns an error in case:
    /// * The given [`EncodingId`] is not a part of [`EncodingSet`].
    /// * It's not possible to find data length of the given [`EncodingId`] (e.g., the data is not valid).
    fn find_data_length(
        &self,
        id: EncodingId,
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error>;

    /// Unpacks data from a binary input.
    ///
    /// # Errors
    ///
    /// An error is returned if:
    /// 1. The given [`EncodingId`] is not a part of [`EncodingSet`].
    /// 2. [`Encoding::unpack_payload()`] implementation failed.
    fn unpack_payload<'de>(
        &self,
        id: EncodingId,
        src: &'de [u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<&'de [u8], Error>;

    /// Returns the tag length of the Encoding.
    ///
    /// # Errors
    ///
    /// Returns an error if [`EncodingSet`] doesn't contain the given [`EncodingId`].
    fn tag_length(&self, id: EncodingId) -> Result<usize, Error>;

    /// Return whether given [`EncodingId`] is in this set.
    fn contains(&self, id: EncodingId) -> bool {
        self.values().contains(&id)
    }
}

// An `Encoding` is also an `EncodingSet` containing itself (for convenience)
impl<T: Encoding + Default> EncodingSet for T {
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
    ) -> Result<Option<usize>, Error> {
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

/// Header with information about the [`Rectangle`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RectangleHeader {
    /// X position on a screen.
    pub x_position: u16,
    /// Y position on a screen.
    pub y_position: u16,
    /// Width of a [`Rectangle`].
    pub width: u16,
    /// Height of a [`Rectangle`].
    pub height: u16,
    /// Used encoding type.
    pub encoding_type: EncodingId,
}

impl RectangleHeader {
    /// Writes [`Rectangle`] into a [`WriteCursor`] in-place.
    ///
    /// # Errors
    ///
    /// Returns an error if the provided buffer is too small to encode [`RectangleHeader`].
    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "RectangleHeader", in: dst, size: Self::FIXED_PART_SIZE);

        dst.write_u16(self.x_position);
        dst.write_u16(self.y_position);
        dst.write_u16(self.width);
        dst.write_u16(self.height);
        dst.write_i32(i32::from(self.encoding_type));

        Ok(())
    }
    /// Reads [`Rectangle`] from a [`ReadCursor`] in-place.
    ///
    /// # Errors
    ///
    /// Returns an error in case the provided buffer is too small to read a [`Rectangle`].
    pub fn read(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_size!(name: "RectangleHeader", in: src, size: Self::FIXED_PART_SIZE);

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

impl FindLength for RectangleHeader {
    const FIXED_PART_SIZE: usize = 2 /* x position */ + 2 /* y position */ + 2 /* width */ + 2 /* height */ + EncodingId::S32_LENGTH /* encoding-type */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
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

    #[expect(
        clippy::renamed_function_params,
        reason = "`encoding_set` matches the concrete `EncodingSet` associated type"
    )]
    fn arbitrary_with_context(
        u: &mut arbitrary::Unstructured<'_>,
        encoding_set: Self::Context<'_>,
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

/// A datatype representing framebuffer pixels.
#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Rectangle<'data> {
    /// Specifies information about rectangle.
    pub header: RectangleHeader,
    /// Rectangles data.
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

/// Owned [`Rectangle`].
pub type OwnedRectangle = Rectangle<'static>;

impl<'data> Rectangle<'data> {
    /// # Note on performance
    ///
    /// Writing a rectangle using this method is generally not optimal.
    /// You should use `RectangleHeader` and write the pixel data in-place.
    /// The main motivation for this method is symmetry and testing convenience.
    ///
    /// # Errors
    ///
    /// Returns an error if [`RectangleHeader::write`] failed.
    pub fn write(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "Rectangle", in: dst, size: self.length());

        self.header.write(dst)?;
        dst.write_slice(&self.encoding_data);
        Ok(())
    }

    /// Returns a length of a [`Rectangle`]'s data.
    pub fn length(&self) -> usize {
        let out = RectangleHeader::FIXED_PART_SIZE.saturating_add(self.encoding_data.len());
        debug_assert_ne!(out, usize::MAX);
        out
    }

    /// Reads [`Rectangle`] from a [`ReadCursor`].
    ///
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * [`RectangleHeader::read`] failed.
    /// * Failed to find encoding data for parsed [`EncodingId`].
    pub fn read(
        src: &mut ReadCursor<'data>,
        encoding_set: &dyn EncodingSet,
        pixel_format: &PixelFormat,
    ) -> Result<Self, Error> {
        let header = RectangleHeader::read(src)?;

        let Some(encoding_data_length) = encoding_set.find_data_length(
            header.encoding_type,
            src.remaining(),
            pixel_format,
            header.width,
            header.height,
        )?
        else {
            return Err(Error::NotEnoughBytes {
                name: "Rectangle",
                received: src.remaining().len(),
                expected: 0,
            });
        };
        let encoding_data = src.read_slice(encoding_data_length);

        Ok(Self {
            header,
            encoding_data: VncSlice::from_slice(encoding_data),
        })
    }

    /// Finds the length of a [`Rectangle`] from binary input.
    ///
    /// # Errors
    ///
    /// Returns a error in one of the following cases:
    /// * It's not possible to find [`Rectangle`] header length.
    /// * Failed to decode [`RectangleHeader`].
    /// * Failed to find rectangle body length.
    pub fn find_length(
        bytes: &[u8],
        encoding_set: &dyn EncodingSet,
        pixel_format: &PixelFormat,
    ) -> Result<Option<usize>, Error> {
        let Some(header_length) = RectangleHeader::find_frame_length(bytes)? else {
            return Ok(None);
        };

        check_size!(in: bytes, size: header_length);

        let mut src = ReadCursor::new(bytes);
        let header = RectangleHeader::read(&mut src)?;

        let Some(encoding_data_length) = encoding_set.find_data_length(
            header.encoding_type,
            src.remaining(),
            pixel_format,
            header.width,
            header.height,
        )?
        else {
            return Ok(None);
        };

        let Some(length) = RectangleHeader::FIXED_PART_SIZE.checked_add(encoding_data_length) else {
            return Err(Error::FieldTooBig {
                name: "RectangleHeader",
                field: "encoding_data_length",
            });
        };

        Ok(Some(length))
    }

    /// Consumes the `Self` and returns [`OwnedRectangle`].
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

    fn arbitrary_with_context(
        u: &mut arbitrary::Unstructured<'data>,
        ctx: Self::Context<'_>,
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
            Ok(Some(length)) => {
                debug_assert!(tag_length <= length);
                let remaining_payload_length = length.saturating_sub(tag_length);
                encoding_data.extend_from_slice(u.bytes(remaining_payload_length)?);
            }
            // Tell the fuzzer the format was incorrect
            Ok(None) | Err(_) => return Err(arbitrary::Error::IncorrectFormat),
        }

        Ok(Self {
            header,
            encoding_data: VncSlice::from_bytes(encoding_data),
        })
    }
}

/// Computes the exact required length for the encoding data of this rectangle.
///
/// # Errors
///
/// Returns an error in case it's not possible to find data length of the given [`Rectangle`]
/// (e.g., the data is not valid).
pub fn required_data_length_for_rectangle(
    encoding_set: &dyn EncodingSet,
    rectangle: &Rectangle<'_>,
    pixel_format: &PixelFormat,
) -> Result<Option<usize>, Error> {
    encoding_set.find_data_length(
        rectangle.header.encoding_type,
        &rectangle.encoding_data,
        pixel_format,
        rectangle.header.width,
        rectangle.header.height,
    )
}

/// Returns whether the rectangle payload has a correct length (required == actual).
pub fn data_length_is_valid_for_rectangle(
    encoding_set: &dyn EncodingSet,
    rectangle: &Rectangle<'_>,
    pixel_format: &PixelFormat,
) -> bool {
    matches!(required_data_length_for_rectangle(encoding_set, rectangle, pixel_format), Ok(Some(length)) if length == rectangle.encoding_data.len())
}
