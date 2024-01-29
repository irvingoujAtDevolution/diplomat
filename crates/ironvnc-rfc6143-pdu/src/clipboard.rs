use alloc::collections::BTreeMap;
use alloc::format;
use core::fmt::{Debug, Formatter};

use bitflags::bitflags;
use ironvnc_core::{Error, ErrorContext, Padding, ReadCursor, VncSlice, VncStr, WriteCursor};

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VncClipboard<'a> {
    Text(VncStr<'a>),
    Extended(ExtendedClipboard<'a>),
}

pub type OwnedVncClipboard = VncClipboard<'static>;

impl<'a> VncClipboard<'a> {
    pub const FIXED_PART_SIZE: usize = 3 /* padding */ + 4 /* length */;

    pub fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_size!(name: "VncClipboardBody", in: src, size: Self::FIXED_PART_SIZE);

        Padding::<3>::read(&mut src);

        let length = src.read_i32().checked_abs().ok_or(Error::Other {
            context: ErrorContext::new("abs on clipboard length exceed valid range of values"),
        })?;

        let length: usize = cast_length!(length, "VncClipboardBody", "body length")?;

        Ok(Some(Self::FIXED_PART_SIZE + length))
    }

    pub fn frame_length(&self) -> usize {
        let body_length = match self {
            VncClipboard::Text(text) => text.as_bytes().len(),
            VncClipboard::Extended(extended) => extended.length(),
        };

        Self::FIXED_PART_SIZE + body_length
    }

    pub fn encode(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "VncClipboardBody", in: dst, size: self.frame_length());

        Padding::<3>::write(dst);

        match self {
            VncClipboard::Text(text) => {
                let length: i32 = cast_length!(text.as_bytes().len(), "VncClipboardBody", "text")?;
                dst.write_i32(length);
                dst.write_slice(text.as_bytes());
            }
            VncClipboard::Extended(extended) => {
                let length: i32 = cast_length!(extended.length(), "VncClipboardBody", "ExtendedClipboard length")?;
                dst.write_i32(-length);
                extended.encode(dst)?;
            }
        }

        Ok(())
    }

    pub fn decode<'de: 'a>(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(name: "VncClipboardBody", in: src, size: Self::FIXED_PART_SIZE);

        Padding::<3>::read(src);

        let length = src.read_i32();

        let length_usize = length.checked_abs().ok_or(Error::Other {
            context: ErrorContext::new("abs on clipboard length exceed valid range of values"),
        })?;
        let length_usize: usize = cast_length!(length_usize, "VncClipboardBody", "body length")?;
        ensure_size!(name: "VncClipboardBody body", in: src, size: length_usize);

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#id123
        // The format of these messages are altered so that length is now signed rather than unsigned.
        // A positive value of length indicates that the message follows the original format with 8859-1 text data
        // A negative value of length indicates that the extended message format is used and
        // abs(length) is the total number of following bytes.
        if length >= 0 {
            let text = src.read_slice(length_usize);
            Ok(Self::Text(VncStr::from_slice(text)))
        } else {
            let extended = ExtendedClipboard::decode(src, length_usize)?;
            Ok(Self::Extended(extended))
        }
    }

    pub fn into_owned(self) -> VncClipboard<'static> {
        match self {
            VncClipboard::Text(text) => VncClipboard::Text(text.into_owned()),
            VncClipboard::Extended(extended) => VncClipboard::Extended(extended.into_owned()),
        }
    }
}

// TODO(@CBenoit): move to ironvnc-rfbext-pdu crate
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtendedClipboard<'a> {
    /// [Indicate which formats and actions that the sender is willing to receive][source].
    ///
    /// [Source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
    Capabilities {
        /// List of supported formats on sender side and the max unsolicited size for each format
        formats: BTreeMap<ClipboardFormat, u32>,
        /// List of supported actions on sender side
        actions: ActionsFlags,
    },
    /// [The recipient should respond with a provide message with the clipboard data for the formats][source].
    ///
    /// [Source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
    Request { formats: FormatsFlags },
    /// [The recipient should send a new notify message indicating which formats are available][source].
    ///
    /// [Source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
    Peek,
    /// [This message indicates which formats are available on the remote side and should be sent
    /// whenever the clipboard change, or as a response to a peek message][source].
    ///
    /// [Source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
    Notify { formats: FormatsFlags },
    /// [Includes the actual clipboard data and should be sent whenever the clipboard changes and
    /// the data for each format is less than the respective specified maximum size, or as a response to a request message][source].
    ///
    /// [Source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
    Provide {
        /// Zlib stream which contains a pair of size and data for each format
        data: VncSlice<'a>,
        /// List of formats for which there is Zlib compressed data
        formats: FormatsFlags,
    },
}

impl<'a> ExtendedClipboard<'a> {
    const FIXED_PART_SIZE: usize = 4 /* flags */;

    /// Size of tag length of max size(unsolicited size) for each format
    const MAX_UNSOLICITED_SIZE_TAG_SIZE: usize = core::mem::size_of::<u32>();

    fn encode(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "ExtendedClipboard", in: dst, size: self.length());

        match self {
            ExtendedClipboard::Capabilities { formats, actions } => {
                dst.write_u16(actions.bits());

                let formats_flags = formats
                    .keys()
                    .copied()
                    .map(|format| format.0)
                    .fold(FormatsFlags::empty(), |acc, value| acc | value)
                    .bits();
                dst.write_u16(formats_flags);

                ensure_size!(name: "max unsolicited size for each format", in: dst, size: formats.len() * Self::MAX_UNSOLICITED_SIZE_TAG_SIZE);
                if formats_flags != 0 {
                    for max_size in formats.values() {
                        dst.write_u32(*max_size);
                    }
                }
            }
            ExtendedClipboard::Request { formats } => {
                dst.write_u16(ActionsFlags::REQUEST.bits());
                dst.write_u16(formats.bits());
            }
            ExtendedClipboard::Peek => {
                dst.write_u16(ActionsFlags::PEEK.bits());
                dst.write_u16(FormatsFlags::empty().bits());
            }
            ExtendedClipboard::Notify { formats } => {
                dst.write_u16(ActionsFlags::NOTIFY.bits());
                dst.write_u16(formats.bits());
            }
            ExtendedClipboard::Provide { data, formats } => {
                dst.write_u16(ActionsFlags::PROVIDE.bits());
                dst.write_u16(formats.bits());

                ensure_size!(name: "Zlib steam which contains pair of size and data for each format", in: dst, size: data.len());
                dst.write_slice(data.as_bytes());
            }
        }

        Ok(())
    }

    fn length(&self) -> usize {
        let body_length = match self {
            ExtendedClipboard::Capabilities { formats, actions: _ } => {
                if formats
                    .keys()
                    .copied()
                    .map(|format| format.0)
                    .fold(FormatsFlags::empty(), |acc, value| acc | value)
                    == FormatsFlags::empty()
                {
                    0
                } else {
                    formats.len() * Self::MAX_UNSOLICITED_SIZE_TAG_SIZE
                }
            }
            ExtendedClipboard::Request { .. } => 0,
            ExtendedClipboard::Peek => 0,
            ExtendedClipboard::Notify { .. } => 0,
            ExtendedClipboard::Provide { data, .. } => data.len(),
        };

        body_length + Self::FIXED_PART_SIZE
    }

    fn decode<'de: 'a>(src: &mut ReadCursor<'de>, mut clipboard_length: usize) -> Result<Self, Error> {
        ensure_size!(name: "ExtendedClipboard", in: src, size: Self::FIXED_PART_SIZE);

        // The message starts with flags. First u16 value represents flags of actions.
        // The next u16 value represent flags of formats.
        // Bit 	Description
        // 0 	text
        // 1 	rtf
        // 2 	html
        // 3 	dib
        // 4 	files
        // 5-15 	Reserved for future formats
        // 16-23 	Reserved
        // 24 	caps
        // 25 	request
        // 26 	peek
        // 27 	notify
        // 28 	provide
        // 29-31 	Reserved for future actions

        let actions = ActionsFlags::from_bits_retain(src.read_u16());
        let formats = FormatsFlags::from_bits_retain(src.read_u16());

        let action = actions.iter().next().ok_or(Error::InvalidMessage {
            name: "ExtendedClipboard",
            field: "action",
            reason: "server hasn't set any action",
        })?;

        if clipboard_length >= Self::FIXED_PART_SIZE {
            clipboard_length -= Self::FIXED_PART_SIZE;
        } else {
            return Err(Error::Other {
                context: ErrorContext::new("clipboard data length is less than ExtendedClipboard header"),
            });
        }

        let out = match action {
            ActionsFlags::CAPS => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
                // If caps is set then the other bits indicate which formats and actions that the sender is willing to receive.
                // Following flags is an array indicating the maximum unsolicited size for each format.

                let formats_count = formats.iter().count();
                ensure_size!(name: "max unsolicited size for each format", in: src, size: formats_count * Self::MAX_UNSOLICITED_SIZE_TAG_SIZE);

                if clipboard_length < formats_count * Self::MAX_UNSOLICITED_SIZE_TAG_SIZE {
                    return Err(Error::Other {
                        context: ErrorContext::new(
                            "clipboard length doesn't include data length of max unsolicited size for each format",
                        ),
                    });
                }

                let mut capabilities_formats = BTreeMap::new();

                if formats.is_empty() {
                    // Server sends empty formats list, but if there is trailing data that, we want to skip it.
                    let _ = src.read_slice(clipboard_length);
                    clipboard_length = 0;
                } else {
                    for format in formats.iter() {
                        let max_size = src.read_u32();
                        let format = ClipboardFormat::new(format.bits())
                            .expect("FormatFlags::iter yields distinct flag values. We mustn't panic here.");
                        capabilities_formats.insert(format, max_size);
                        clipboard_length -= Self::MAX_UNSOLICITED_SIZE_TAG_SIZE;
                    }
                }

                Ok(Self::Capabilities {
                    actions,
                    formats: capabilities_formats,
                })
            }
            ActionsFlags::REQUEST => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
                // The recipient should respond with a provide message with the clipboard data
                // for the formats indicated in flags. No other data is provided with this message.

                Ok(Self::Request { formats })
            }
            ActionsFlags::PEEK => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
                // The recipient should send a new notify message indicating which formats are available.
                // No other bits in flags need to be set and no other data is provided with this message.

                Ok(Self::Peek)
            }
            ActionsFlags::NOTIFY => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
                // This message indicates which formats are available on the remote side and should be sent whenever the clipboard changes,
                // or as a response to a peek message. The available formats are specified in flags and no other data is provided with this message.

                Ok(Self::Notify { formats })
            }
            ActionsFlags::PROVIDE => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
                // This message includes the actual clipboard data and should be sent whenever
                // the clipboard changes and the data for each format is less than the respective
                // specified maximum size, or as a response to a request message.
                //
                // The header is followed by a Zlib [3] stream which contains a pair of size and data
                // for each format indicated in caps.
                ensure_size!(name: "Zlib steam which contains pair of size and data for each format", in: src, size: clipboard_length);

                let data = VncSlice::from_slice(src.read_slice(clipboard_length));
                clipboard_length -= data.len();

                Ok(Self::Provide {
                    formats: formats.into_iter().collect(),
                    data,
                })
            }
            _ => {
                return Err(Error::InvalidMessage {
                    name: "ExtendedClipboard",
                    field: "action",
                    reason: "unknown action value",
                })
            }
        };

        if clipboard_length != 0 {
            return Err(Error::Other {
                context: ErrorContext::new("leftover data after parsing ExtendedClipboard").with_reason(format!(
                    "got {clipboard_length} remaining bytes of clipboard after decoding ExtendedClipboard"
                )),
            });
        }

        out
    }

    fn into_owned(self) -> ExtendedClipboard<'static> {
        match self {
            ExtendedClipboard::Capabilities { formats, actions } => {
                ExtendedClipboard::Capabilities { formats, actions }
            }
            ExtendedClipboard::Request { formats } => ExtendedClipboard::Request { formats },
            ExtendedClipboard::Peek => ExtendedClipboard::Peek,
            ExtendedClipboard::Notify { formats } => ExtendedClipboard::Notify { formats },
            ExtendedClipboard::Provide { data, formats } => ExtendedClipboard::Provide {
                data: data.into_owned(),
                formats,
            },
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for ExtendedClipboard<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(5)? {
            0 => {
                let formats = u.arbitrary()?;
                let mut actions: ActionsFlags = u.arbitrary()?;
                actions.insert(ActionsFlags::CAPS);

                Ok(Self::Capabilities { formats, actions })
            }
            1 => Ok(Self::Request {
                formats: u.arbitrary()?,
            }),
            2 => Ok(Self::Peek),
            3 => Ok(Self::Notify {
                formats: u.arbitrary()?,
            }),
            4 => Ok(Self::Provide {
                formats: u.arbitrary()?,
                data: u.arbitrary()?,
            }),
            _ => unreachable!(),
        }
    }
}

/// Represents a single distinct format value. The available formats are the same as for `FormatsFlags`.
#[derive(Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
pub struct ClipboardFormat(FormatsFlags);

impl ClipboardFormat {
    const TEXT: Self = ClipboardFormat(FormatsFlags::TEXT);
    const RTF: Self = ClipboardFormat(FormatsFlags::RTF);
    const HTML: Self = ClipboardFormat(FormatsFlags::HTML);
    const DIB: Self = ClipboardFormat(FormatsFlags::DIB);
    const FILES: Self = ClipboardFormat(FormatsFlags::FILES);

    /// Returns None if `value` contains more than one format value
    pub fn new(value: u16) -> Option<ClipboardFormat> {
        let flags = FormatsFlags::from_bits_retain(value);
        if flags.iter().count() == 1 {
            Some(Self(flags))
        } else {
            None
        }
    }
}

impl From<ClipboardFormat> for u16 {
    fn from(value: ClipboardFormat) -> Self {
        value.0.bits()
    }
}

impl From<ClipboardFormat> for FormatsFlags {
    fn from(value: ClipboardFormat) -> Self {
        value.0
    }
}

impl Debug for ClipboardFormat {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        match *self {
            ClipboardFormat::TEXT => write!(f, "TEXT"),
            ClipboardFormat::RTF => write!(f, "RTF"),
            ClipboardFormat::HTML => write!(f, "HTML"),
            ClipboardFormat::DIB => write!(f, "DIB"),
            ClipboardFormat::FILES => write!(f, "DIB"),
            unknown => write!(f, "UNKNOWN({})", unknown.0.bits()),
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'arbitrary> arbitrary::Arbitrary<'arbitrary> for ClipboardFormat {
    fn arbitrary(u: &mut arbitrary::Unstructured<'arbitrary>) -> arbitrary::Result<Self> {
        u.choose_index(16).map(|index| {
            ClipboardFormat::new(1 << index).expect("1 << index shift gives perfect format value. We mustn't panic.")
        })
    }
}

// https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
// The different formats are:
//
//  * text  -   Plain, unformatted text using the UTF-8 encoding. End of line is represented by
//              carriage-return and linefeed / newline pairs (values 13 and 10). The text must be followed
//              by a terminating null even though the length is also explicitly given.
//  * rtf   -   Microsoft Rich Text Format.
//  * html  -   Microsoft HTML clipboard fragments.
//  * dib   -   Microsoft Device Independent Bitmap v5. A file header must not be include

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct FormatsFlags: u16 {
        const TEXT = 1 << 0;
        const RTF = 1 << 1;
        const HTML = 1 << 2;
        const DIB = 1 << 3;
        const FILES = 1 << 4;

        const RESERVED5 = 1 << 5;
        const RESERVED6 = 1 << 6;
        const RESERVED7 = 1 << 7;
        const RESERVED8 = 1 << 8;
        const RESERVED9 = 1 << 9;
        const RESERVED10 = 1 << 10;
        const RESERVED11 = 1 << 11;
        const RESERVED12 = 1 << 12;
        const RESERVED13 = 1 << 13;
        const RESERVED14 = 1 << 14;
        const RESERVED15 = 1 << 15;

        const _ = !0;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct ActionsFlags: u16 {
        const CAPS = 1 << 8;
        const REQUEST = 1 << 9;
        const PEEK = 1 << 10;
        const NOTIFY = 1 << 11;
        const PROVIDE = 1 << 12;

        const _ = !0;
    }
}
