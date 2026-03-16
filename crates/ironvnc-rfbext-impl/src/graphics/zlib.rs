extern crate alloc;

use alloc::vec::Vec;

use imgref::ImgRef;
use ironvnc_compression::zlib;
use ironvnc_core::{Error, WriteBuf};
use ironvnc_graphics::{Framebuffer, PixelsDecoder, PixelsEncoder, Region};
use ironvnc_rfc6143_impl::raw::{RawDecoder, RawEncoder};
use rgb::RGB8;

/// Zlib encoding decoder
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zlib-encoding)
///
/// The zlib encoding uses zlib to compress rectangles encoded according to the Raw Encoding.
#[derive(Debug)]
pub struct ZlibDecoder {
    raw_decoder: RawDecoder,
    zlib_decompressor: zlib::Decompressor,
    zlib_buf: Vec<u8>,
}

impl ZlibDecoder {
    pub fn new(raw_decoder: RawDecoder) -> Self {
        Self {
            raw_decoder,
            zlib_decompressor: zlib::Decompressor::new(zlib::DecompressionConfig::default().with_header()),
            zlib_buf: Vec::with_capacity(2048),
        }
    }

    /// Performs the equivalent of replacing the decompression state of the inner [zlib decompressor][`flate2::mem::Decompress`]
    /// with a freshly allocated copy.
    ///
    /// This function may not allocate memory, though, and attempts to reuse any
    /// previously existing resources.
    ///
    /// The argument provided here indicates whether the reset state will
    /// attempt to decode a zlib header first or not.
    pub fn reset(&mut self, zlib_header: bool) {
        self.zlib_decompressor.reset(zlib_header)
    }
}

impl PixelsDecoder for ZlibDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        // Move the internal Vec into a temporary WriteBuf without shrinking its capacity.
        let mut zlib_buf = WriteBuf::from_vec(core::mem::take(&mut self.zlib_buf));
        self.zlib_decompressor.decompress(raw_data, &mut zlib_buf)?;
        let result = self.raw_decoder.decode(zlib_buf.filled(), region, framebuffer);
        // Recover the Vec to retain its (possibly grown) capacity for the next decode call.
        self.zlib_buf = zlib_buf.into_inner();
        result
    }
}

/// Zlib encoding encoder
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zlib-encoding)
///
/// The zlib encoding uses zlib to compress rectangles encoded according to the Raw Encoding.
#[derive(Debug)]
pub struct ZlibEncoder {
    raw_encoder: RawEncoder,
    zlib_compressor: zlib::Compressor,
}

impl ZlibEncoder {
    pub fn new(raw_encoder: RawEncoder) -> Self {
        Self {
            raw_encoder,
            zlib_compressor: zlib::Compressor::new(zlib::CompressionConfig::default().with_header()),
        }
    }
}

impl PixelsEncoder for ZlibEncoder {
    type Data<'d> = ImgRef<'d, RGB8>;

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        if data.buf().is_empty() {
            return Ok(Vec::new());
        }

        let raw_buf = self.raw_encoder.encode(data)?;

        let mut compressed = WriteBuf::from_vec(Vec::with_capacity(raw_buf.len()));

        self.zlib_compressor.compress(&raw_buf, &mut compressed)?;

        let compressed_size = compressed.filled().len();
        let mut compressed = compressed.into_inner();
        compressed.truncate(compressed_size);

        Ok(compressed)
    }
}
