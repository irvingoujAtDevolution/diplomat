//! Pixel data in a specific encoding to send after a FramebufferUpdate message

use bytes::Bytes;

/// Raw pixel data, the simplest encoding type.
///
/// In this case the data consists of width * height pixel values (where width and height are the width and height of the rectangle).
/// The values simply represent each pixel in left-to-right scanline order.
/// All RFB clients must be able to cope with pixel data in this raw encoding,
/// and RFB servers should only produce raw encoding unless the client specifically asks for some other encoding type.
// NOTE: I’m not sure this struct is useful at all. It might be good enough to simply write the bytes directly into the stream.
pub struct RawEncoding {
    pub pixels: Bytes,
}

// NOTE: more exotic encodings (those not found in RFC6143) should go into a separate crate
