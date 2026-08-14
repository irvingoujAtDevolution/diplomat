//! Zlib decompression implementation.
//!
//! NOTE: current implementation is based on `flate2` library, which is not `no_std` compatible.
//! However, it is possible to change the backend later down the line (current module API is `no_std`-ready)

pub use flate2::FlushCompress;
use flate2::{Compress, Compression, Decompress, FlushDecompress, Status};
use ironvnc_core::{Error, ErrorContext, WriteBuf, cast_length};

const CHUNK_SIZE: usize = 1024;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
#[repr(u32)]
pub enum CompressionLevel {
    Level0 = 0,
    Level1 = 1,
    Level2 = 2,
    Level3 = 3,
    Level4 = 4,
    Level5 = 5,
    #[default]
    Level6 = 6,
    Level7 = 7,
    Level8 = 8,
    Level9 = 9,
}

impl CompressionLevel {
    pub fn best() -> Self {
        CompressionLevel::Level9
    }

    pub fn fast() -> Self {
        // `zlib-rs` barely compress data with the first compression level, so we need to use the second one.
        CompressionLevel::Level2
    }

    pub fn none() -> Self {
        CompressionLevel::Level0
    }
}

impl From<CompressionLevel> for u32 {
    #[expect(
        clippy::as_conversions,
        reason = "guarantees discriminant layout, and as is the only way to cast enum -> primitive"
    )]
    fn from(value: CompressionLevel) -> Self {
        value as u32
    }
}

/// Zlib decompression configuration.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct DecompressionConfig {
    header_included: bool,
    max_output_size: Option<usize>,
}

impl DecompressionConfig {
    /// Expect the input to include the zlib header.
    #[must_use]
    pub fn with_header(mut self) -> Self {
        self.header_included = true;
        self
    }

    /// Limit the number of bytes produced by the decompressor.
    #[must_use]
    pub fn with_max_output_size(mut self, max_output_size: usize) -> Self {
        self.max_output_size = Some(max_output_size);
        self
    }
}

/// Zlib decompressor.
#[derive(Debug)]
pub struct Decompressor {
    inner: Decompress,
    max_output_size: Option<usize>,
}

impl Decompressor {
    pub fn new(config: DecompressionConfig) -> Self {
        Self {
            inner: Decompress::new(config.header_included),
            max_output_size: config.max_output_size,
        }
    }

    /// Decompresses the input data via Zlib algorithm.
    ///
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * The `compressed` data is invalid.
    /// * The total data length decompressed by [`Decompressor`] cannot be represented as `usize`.
    /// * The configured maximum output size is exceeded.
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

            if self.max_output_size.is_some_and(|limit| written_after > limit) {
                return Err(decompression_error("maximum output size exceeded".to_owned()));
            }

            output.write_slice(&buf[0..written_len]);
            compressed = &compressed[read_len..];

            match status {
                Status::BufError => {
                    if written_len == 0 && read_len == 0 {
                        break;
                    }
                    if written_len == 0 {
                        return Err(decompression_error("invalid input data".to_owned()));
                    }
                }
                Status::StreamEnd => break,
                Status::Ok => {}
            }
        }

        Ok(())
    }

    /// Performs the equivalent of replacing the decompression state of the inner [decompressor][`flate2::Decompress`]
    /// with a freshly allocated copy.
    ///
    /// This function may not allocate memory, though, and attempts to reuse any
    /// previously existing resources.
    ///
    /// The argument provided here indicates whether the reset state will
    /// attempt to decode a zlib header first or not.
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressionConfig {
    header_included: bool,
    flush_compress: FlushCompress,
    compression_level: CompressionLevel,
    // Since `Sync`, `Partial` and `Full` modes compress all input buffer into an output buffer,
    // we can't really make it bigger in a runtime with a loop.
    // So it's nice to have the ability to set the output buffer's size.
    output_buffer_size: usize,
}

impl Default for CompressionConfig {
    fn default() -> Self {
        Self {
            header_included: false,
            flush_compress: FlushCompress::Finish,
            // `zlib-rs` barely compress data with the first compression level, so we need to use the second one.
            compression_level: CompressionLevel::Level2,
            output_buffer_size: CHUNK_SIZE,
        }
    }
}

impl CompressionConfig {
    /// Include the zlib header in the output.
    #[must_use]
    pub fn with_header(mut self) -> Self {
        self.header_included = true;
        self
    }

    #[must_use]
    pub fn with_flush(mut self, flush_compress: FlushCompress) -> Self {
        self.flush_compress = flush_compress;
        self
    }

    #[must_use]
    pub fn with_level(mut self, level: CompressionLevel) -> Self {
        self.compression_level = level;
        self
    }

    #[must_use]
    pub fn with_output_buffer_size(mut self, output_buffer_size: usize) -> Self {
        self.output_buffer_size = output_buffer_size;
        self
    }
}

/// Zlib compressor.
#[derive(Debug)]
pub struct Compressor {
    inner: Compress,
    flush_compress: FlushCompress,
    output_buffer_size: usize,
}

impl Compressor {
    pub fn new(config: CompressionConfig) -> Self {
        Self {
            inner: Compress::new(
                Compression::new(u32::from(config.compression_level)),
                config.header_included,
            ),
            flush_compress: config.flush_compress,
            output_buffer_size: config.output_buffer_size,
        }
    }

    /// Compresses the input data via Zlib algorithm.
    ///
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * The [`Compress::compress`] fails.
    /// * The [`Decompress::total_in`] or [`Decompress::total_out`] cannot be presented as `usize`.
    pub fn compress(&mut self, mut input: &[u8], output: &mut WriteBuf) -> Result<(), Error> {
        output.initialize(self.output_buffer_size);

        loop {
            let read_before: usize = cast_length!(self.inner.total_in(), "Zlib compressor", "read bytes")?;
            let written_before: usize = cast_length!(self.inner.total_out(), "Zlib compressor", "written bytes")?;

            let status = self
                .inner
                .compress(input, output.unfilled_mut(), self.flush_compress)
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
                Status::Ok => {
                    // Zlib has a few flush compression mods:
                    // `Sync`, `Full` and `Partial`: pending output is flushed to the output buffer and the output is aligned on a byte boundary.
                    // `None`: the underlying stream to decide how much data to accumulate before producing output.
                    // `Finish`: indicates that the pending input is processed and pending output is flushed.
                    // This way we have to exit on any mode differ from `Finish` as otherwise we have an infinitive loop here.
                    if let FlushCompress::Finish = self.flush_compress {
                        continue;
                    }

                    break;
                }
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
