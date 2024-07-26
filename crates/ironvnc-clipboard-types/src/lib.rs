#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

/// Clipboard Action as defined in [RFB protocol for the extended clipboard pseudo-encoding][source].
///
/// [source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
#[derive(Debug, PartialEq, Clone, Eq)]
pub enum ExtendedClipboard {
    /// Indicate which formats and actions that the sender is willing to receive
    Capabilities {
        /// List of supported formats on sender side and the max unsolicited size for each format.
        formats: BTreeMap<ClipboardFormat, u32>,
        /// List of supported actions on sender side.
        actions: BTreeSet<Action>,
    },
    /// The recipient should respond with a provide message with the clipboard data for the formats
    Request { formats: BTreeSet<ClipboardFormat> },
    /// The recipient should send a new notify message indicating which formats are available
    Peek,
    /// This message indicates which formats are available on the remote side and should be sent
    /// whenever the clipboard change, or as a response to a peek message
    Notify { formats: BTreeSet<ClipboardFormat> },
    /// Includes the actual clipboard data and should be sent whenever the clipboard changes and
    /// the data for each format is less than the respective specified maximum size, or as a response to a request message
    Provide {
        /// Zlib stream which contains a pair of size and data for each format
        data: Vec<u8>,
        /// List of formats for which there is Zlib compressed data
        formats: BTreeSet<ClipboardFormat>,
    },
}

/// Clipboard action and data
#[derive(Debug, PartialEq, Clone, Eq)]
pub enum Clipboard {
    /// Represents a [ISO 8859-1 (Latin-1) text clipboard format][source]
    ///
    /// [source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#clientcuttext
    Text(String),
    /// Represents an extended clipboard format    
    ///
    /// Works only with mutual support.
    Extended(ExtendedClipboard),
}

impl Clipboard {
    /// Creates a new text clipboard.
    pub fn new_text(text: String) -> Self {
        Self::Text(text)
    }
}

impl Clipboard {
    /// Creates a new extended capabilities' clipboard.
    ///
    /// Capabilities indicates which formats and actions that the sender is willing to receive.
    ///
    /// # Parameters
    /// - `actions`: A set of [`Action`] enums representing supported actions on sender side.
    /// - `formats`: A [`BTreeMap`] mapping [`ClipboardFormat`] enums to their respective
    ///   IDs. Represents supported formats on sender side and the max unsolicited size for each format.
    pub fn extended_capabilities(actions: BTreeSet<Action>, formats: BTreeMap<ClipboardFormat, u32>) -> Self {
        Self::Extended(ExtendedClipboard::Capabilities { actions, formats })
    }

    /// Creates a new extended request clipboard.
    ///
    /// # Parameters
    /// - `formats`: A set of [`ClipboardFormat`] enums representing the formats in
    ///   which data can be requested.
    pub fn extended_request(formats: BTreeSet<ClipboardFormat>) -> Self {
        Self::Extended(ExtendedClipboard::Request { formats })
    }

    /// Creates a new extended peek clipboard.
    pub fn extended_peek() -> Self {
        Self::Extended(ExtendedClipboard::Peek)
    }

    /// Creates a new extended notify clipboard.
    ///
    /// # Parameters
    /// - `formats`: A set of [`ClipboardFormat`] enums representing the formats that are available
    ///   on the remote side and should be sent whenever the clipboard changes.
    pub fn extended_notify(formats: BTreeSet<ClipboardFormat>) -> Self {
        Self::Extended(ExtendedClipboard::Notify { formats })
    }

    /// Creates a new extended provide clipboard.
    ///
    /// # Parameters
    /// - `data`: A vector of bytes representing the data to be provided.
    /// - `formats`: A set of [`ClipboardFormat`] enums representing the formats
    ///   in which the data is provided.
    pub fn extended_provide(data: Vec<u8>, formats: BTreeSet<ClipboardFormat>) -> Self {
        Self::Extended(ExtendedClipboard::Provide { data, formats })
    }
}

/// Formats of clipboard.
#[derive(Debug, PartialEq, Ord, PartialOrd, Eq, Copy, Clone)]
pub enum ClipboardFormat {
    /// Plain, unformatted text using the UTF-8 encoding. End of line is represented
    /// by carriage-return and linefeed / newline pairs (values 13 and 10).
    /// The text must be followed by a terminating null even though the length is also explicitly given.
    Text,
    /// Microsoft Rich Text Format.
    RTF,
    /// Microsoft HTML clipboard fragments.
    HTML,
    /// Microsoft Device Independent Bitmap v5. A file header must not be included.
    DIB,
    /// Currently reserved but not defined.
    FILES,
}

/// [Clipboard action type][source]
///
/// [source]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7727extended-clipboard-pseudo-encoding
#[derive(Debug, PartialEq, Ord, PartialOrd, Eq, Copy, Clone)]
pub enum Action {
    /// The client may send a message with caps set back to indicate its capabilities.
    /// Otherwise, the client is assumed to support text, rtf, html, request, notify and provide
    /// and a maximum size of 20 MiB for text and 0 bytes for the other types.
    Capabilities,
    /// The recipient should respond with a provide message with the clipboard data for the
    /// formats indicated in flags. No other data is provided with this message.
    Request,
    /// The recipient should send a new notify message indicating which formats are available.
    /// No other bits in flags need to be set and no other data is provided with this message.
    Peek,
    /// This message indicates which formats are available on the remote side and should be sent
    /// whenever the clipboard changes, or as a response to a peek message. The available
    /// formats are specified in flags and no other data is provided with this message.
    Notify,
    /// This message includes the actual clipboard data and should be sent whenever
    /// the clipboard changes and the data for each format is less than the respective
    /// specified maximum size, or as a response to a request message.
    Provide,
}
