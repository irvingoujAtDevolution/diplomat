use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use flate2::{Compress, Compression, FlushCompress, Status};
use ironvnc_pdu::cast_length;

use super::raw::RawEncoder;
use super::PixelsEncoder;
use crate::framebuffer::Color;
use crate::Error;

/// Zlib encoding encoder
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zlib-encoding)
///
/// The zlib encoding uses zlib to compress rectangles encoded according to the Raw Encoding.
#[derive(Debug)]
pub struct ZlibEncoder {
    raw_encoder: RawEncoder,
    compressor: Compress,
}

impl ZlibEncoder {
    pub fn new(raw_encoder: RawEncoder) -> Self {
        Self {
            raw_encoder,
            compressor: Compress::new(Compression::fast(), /* zlib header */ true),
        }
    }
}

impl PixelsEncoder for ZlibEncoder {
    type Data<'d> = &'d [Color];

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        let raw_buf = self.raw_encoder.encode(data)?;

        let mut data_to_compress = raw_buf.as_slice();
        let mut total_written = 0;

        let mut compressed_pixels = vec![0; raw_buf.len()];

        loop {
            let read_before: usize = cast_length!(self.compressor.total_in(), "Zlib compressor", "read bytes")?;
            let written_before: usize = cast_length!(self.compressor.total_out(), "Zlib compressor", "written bytes")?;

            let status = self
                .compressor
                .compress(
                    data_to_compress,
                    &mut compressed_pixels[total_written..],
                    FlushCompress::Finish,
                )
                .map_err(|err| Error::new("Zlib compression failed").with_reason(err.to_string().into()))?;

            let read_after: usize = cast_length!(self.compressor.total_in(), "Zlib compressor", "read bytes")?;
            let written_after: usize = cast_length!(self.compressor.total_out(), "Zlib compressor", "written bytes")?;

            let read_len = read_after - read_before;
            let written_len = written_after - written_before;

            total_written += written_len;
            data_to_compress = &data_to_compress[read_len..];

            match status {
                Status::BufError => {
                    let len = compressed_pixels.len();
                    compressed_pixels.resize(len * 2, 0);
                }
                Status::StreamEnd => break,
                Status::Ok => {}
            }
        }

        Ok(compressed_pixels[0..total_written].to_vec())
    }
}
