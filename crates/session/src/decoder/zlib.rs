use alloc::string::ToString;
use alloc::vec::Vec;

use flate2::{Decompress, FlushDecompress, Status};
use ironvnc_graphics::{Framebuffer, Rectangle};
use ironvnc_pdu::{cast_length, Error, ErrorContext};

use super::raw::RawDecoder;
use super::PixelsDecoder;

/// Zlib encoding decoder
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#zlib-encoding)
///
/// The zlib encoding uses zlib to compress rectangles encoded according to the Raw Encoding.
#[derive(Debug)]
pub struct ZlibDecoder {
    raw_decoder: RawDecoder,
    decompressor: Decompress,
}

impl ZlibDecoder {
    pub fn new(raw_decoder: RawDecoder) -> Self {
        Self {
            raw_decoder,
            decompressor: Decompress::new(/* zlib header */ true),
        }
    }
}

impl PixelsDecoder for ZlibDecoder {
    fn decode(
        &mut self,
        mut raw_data: &[u8],
        framebuffer: &Framebuffer,
        rectangle: &mut Rectangle,
    ) -> Result<(), Error> {
        let mut decompressed_data = Vec::new();
        let mut buf = [0; 1024];

        loop {
            let read_before: usize = cast_length!(self.decompressor.total_in(), "Zlib decompressor", "read bytes")?;
            let written_before: usize =
                cast_length!(self.decompressor.total_out(), "Zlib decompressor", "written bytes")?;

            let status = self
                .decompressor
                .decompress(raw_data, &mut buf, FlushDecompress::Finish)
                .map_err(|err| Error::Other {
                    context: ErrorContext::new("Zlib decompression failed").with_reason(err.to_string()),
                })?;

            let read_after: usize = cast_length!(self.decompressor.total_in(), "Zlib decompressor", "read bytes")?;
            let written_after: usize =
                cast_length!(self.decompressor.total_out(), "Zlib decompressor", "written bytes")?;

            let read_len = read_after - read_before;
            let written_len = written_after - written_before;

            decompressed_data.extend_from_slice(&buf[0..written_len]);
            raw_data = &raw_data[read_len..];

            match status {
                Status::BufError => {
                    if written_len == 0 && read_len == 0 {
                        break;
                    }
                    if written_len == 0 {
                        return Err(Error::Other {
                            context: ErrorContext::new("Decompression error").with_reason("Invalid input data"),
                        });
                    }
                }
                Status::StreamEnd => break,
                Status::Ok => {}
            }
        }

        self.raw_decoder.decode(&decompressed_data, framebuffer, rectangle)
    }
}
