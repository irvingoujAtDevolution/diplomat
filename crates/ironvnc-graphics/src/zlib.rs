use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use imgref::ImgRef;
use ironvnc_core::{cast_length, Error, ErrorContext};
use rgb::RGB8;

use crate::raw::{RawDecoder, RawEncoder};
use crate::{Framebuffer, ImgRegion, PixelsDecoder, PixelsEncoder};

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
        rectangle: &mut ImgRegion,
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
    type Data<'d> = ImgRef<'d, RGB8>;

    fn encode(&mut self, data: Self::Data<'_>) -> Result<Vec<u8>, Error> {
        if data.buf().is_empty() {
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
                .map_err(|err| Error::Other {
                    context: ErrorContext::new("Zlib compression failed").with_reason(err.to_string()),
                })?;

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
