//! Zlib decompression implementation.
//!
//! NOTE: current implementation is based on `flate2` library, which is not `no_std` compatible.
//! However, it is possible to change the backend later down the line (current module API is `no_std`-ready)

use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use ironvnc_core::{cast_length, Error, ErrorContext, WriteBuf};

const CHUNK_SIZE: usize = 1024;

/// Zlib decompression configuration.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct DecompressionConfig {
    header_included: bool,
}

impl DecompressionConfig {
    /// Expect the input to include the zlib header.
    pub fn with_header(mut self) -> Self {
        self.header_included = true;
        self
    }
}

/// Zlib decompressor.
#[derive(Debug)]
pub struct Decompressor {
    inner: Decompress,
}

impl Decompressor {
    pub fn new(config: DecompressionConfig) -> Self {
        Self {
            inner: Decompress::new(config.header_included),
        }
    }

    /// Decompresses the input data via Zlib algorithm.
    pub fn decompress(&mut self, mut compressed: &[u8], output: &mut WriteBuf) -> Result<(), Error> {
        let mut buf = [0; CHUNK_SIZE];

        loop {
            let read_before: usize = cast_length!(self.inner.total_in(), "Zlib decompressor", "read bytes")?;
            let written_before: usize = cast_length!(self.inner.total_out(), "Zlib decompressor", "written bytes")?;

            let status = self
                .inner
                .decompress(compressed, &mut buf, FlushDecompress::Finish)
                .map_err(|err| decompression_error(err.to_string()))?;

            let read_after: usize = cast_length!(self.inner.total_in(), "Zlib decompressor", "read bytes")?;
            let written_after: usize = cast_length!(self.inner.total_out(), "Zlib decompressor", "written bytes")?;

            let read_len = read_after - read_before;
            let written_len = written_after - written_before;

            output.write_slice(&buf[0..written_len]);
            compressed = &compressed[read_len..];

            match status {
                Status::BufError => {
                    if written_len == 0 && read_len == 0 {
                        break;
                    }
                    if written_len == 0 {
                        return Err(decompression_error("invalid input data".to_string()));
                    }
                }
                Status::StreamEnd => break,
                Status::Ok => {}
            }
        }

        Ok(())
    }

    pub fn reset(&mut self, zlib_header: bool) {
        self.inner.reset(zlib_header)
    }
}

fn decompression_error(reason: String) -> Error {
    Error::Other {
        context: ErrorContext::new("Zlib decompression error").with_reason(reason),
    }
}

/// Zlib compression configuration.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CompressionConfig {
    header_included: bool,
}

impl CompressionConfig {
    /// Include the zlib header in the output.
    pub fn with_header(mut self) -> Self {
        self.header_included = true;
        self
    }
}

/// Zlib compressor.
#[derive(Debug)]
pub struct Compressor {
    inner: Compress,
}

impl Compressor {
    pub fn new(config: CompressionConfig) -> Self {
        Self {
            inner: Compress::new(Compression::fast(), config.header_included),
        }
    }

    /// Compresses the input data via Zlib algorithm.
    pub fn compress(&mut self, mut input: &[u8], output: &mut WriteBuf) -> Result<(), Error> {
        output.initialize(CHUNK_SIZE);

        loop {
            let read_before: usize = cast_length!(self.inner.total_in(), "Zlib compressor", "read bytes")?;
            let written_before: usize = cast_length!(self.inner.total_out(), "Zlib compressor", "written bytes")?;

            let status = self
                .inner
                .compress(input, output.unfilled_mut(), FlushCompress::Finish)
                .map_err(|err| compression_error(err.to_string()))?;

            let read_after: usize = cast_length!(self.inner.total_in(), "Zlib compressor", "read bytes")?;
            let written_after: usize = cast_length!(self.inner.total_out(), "Zlib compressor", "written bytes")?;

            let read_len = read_after - read_before;
            let written_len = written_after - written_before;

            output.advance(written_len);
            input = &input[read_len..];

            match status {
                Status::BufError => {
                    output.initialize(CHUNK_SIZE);
                }
                Status::StreamEnd => break,
                Status::Ok => {}
            }
        }

        Ok(())
    }

    pub fn reset(&mut self) {
        self.inner.reset()
    }
}

fn compression_error(reason: String) -> Error {
    Error::Other {
        context: ErrorContext::new("Zlib compression error").with_reason(reason),
    }
}
