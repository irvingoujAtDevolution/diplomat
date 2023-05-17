use alloc::string::ToString;
use alloc::vec::Vec;

use flate2::{Decompress, FlushDecompress, Status};
use ironvnc_pdu::cast_length;

use super::raw::RawDecoder;
use super::PixelsDecoder;
use crate::framebuffer::{Framebuffer, Rectangle};
use crate::Error;

/// Zlib encoding decoder
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zlib-encoding)
///
/// The zlib encoding uses zlib to compress rectangles encoded according to the Raw Encoding.
#[derive(Debug, Clone)]
pub struct ZlibDecoder {
    raw_decoder: RawDecoder,
}

impl ZlibDecoder {
    pub fn new(raw_decoder: RawDecoder) -> Self {
        Self { raw_decoder }
    }
}

impl PixelsDecoder for ZlibDecoder {
    fn decode(&self, mut raw_data: &[u8], framebuffer: &Framebuffer, rectangle: &mut Rectangle) -> Result<(), Error> {
        let mut decompressor = Decompress::new(/* zlib header */ true);

        let mut decompressed_data = Vec::new();
        let mut buf = [0; 1024];

        loop {
            let read_before: usize = cast_length!(decompressor.total_in(), "Zlib decompressor", "read bytes")?;
            let written_before: usize = cast_length!(decompressor.total_out(), "Zlib decompressor", "written bytes")?;

            let status = decompressor
                .decompress(raw_data, &mut buf, FlushDecompress::Finish)
                .map_err(|err| Error::new("Zlib decompression failed").with_reason(err.to_string().into()))?;

            let read_after: usize = cast_length!(decompressor.total_in(), "Zlib decompressor", "read bytes")?;
            let written_after: usize = cast_length!(decompressor.total_out(), "Zlib decompressor", "written bytes")?;

            let read_len = read_after - read_before;
            let written_len = written_after - written_before;

            decompressed_data.extend_from_slice(&buf[0..written_len]);
            raw_data = &raw_data[read_len..];

            match status {
                Status::BufError => {
                    if written_len == 0 {
                        return Err(Error::new("Decompression error").with_reason("Invalid input data".into()));
                    }
                }
                Status::StreamEnd => break,
                Status::Ok => {}
            }
        }

        self.raw_decoder.decode(&decompressed_data, framebuffer, rectangle)
    }
}
