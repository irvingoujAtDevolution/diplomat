use bitreader::BitReader;
use imgref::Img;
use ironvnc_compression::zlib::{DecompressionConfig, Decompressor};
use ironvnc_core::{ensure_size, Error, ErrorContext, PixelFormat, ReadCursor, StaticName, WriteBuf};
use ironvnc_graphics::{validate_region, Framebuffer, PixelsDecoder, Region};
use ironvnc_rfbext_pdu::encoding::{Tight, TightCompressionMethod, TightFilter};
use ironvnc_rfc6143_impl::raw::{decode_pixel_from_bytes, decode_pixel_from_bytes_scaled, BE, LE};
use png::{Decoder, Transformations};
use rgb::{ComponentMap, RGB, RGB8};
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;
use zune_jpeg::JpegDecoder;

const STREAM_ID_MASK: u8 = 0x30;

const BITS_PER_BYTE: usize = 8;

// https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
// > To reduce implementation complexity, the width of any Tight-encoded rectangle cannot exceed 2048 pixels.
// > If a wider rectangle is desired, it must be split into several rectangles and each one should be encoded separately.
const TIGHT_MAX_SIZE: usize = 2048;

type PixelsFromBytesFn = fn(&PixelFormat, &PixelFormat, &[u8]) -> RGB8;

#[derive(Debug)]
pub struct TightDecoder {
    pixel_from_bytes_fn: PixelsFromBytesFn,
    bpp: usize,
    decompressors: [Decompressor; 4],
    source_pixel_format: PixelFormat,
    display_pixel_format: PixelFormat,
    zlib_buffer: WriteBuf,
}

impl TightDecoder {
    /// Constructs a new [`TightDecoder`].
    pub fn new_with_display_pixel_format(
        source_pixel_format: PixelFormat,
        display_pixel_format: PixelFormat,
    ) -> Result<Self, Error> {
        if !source_pixel_format.is_well_defined() {
            return Err(Error::Other {
                context: ErrorContext::new("source pixel format max values must be in the range [1; 255]"),
            });
        }

        if !display_pixel_format.is_well_defined() {
            return Err(Error::Other {
                context: ErrorContext::new("display pixel format max values must be in the range [1; 255]"),
            });
        }

        let zlib_config = DecompressionConfig::default().with_header();

        let bpp = Tight::bytes_per_pixel(&source_pixel_format);
        if bpp != 2 && bpp != 3 && bpp != 4 {
            return Err(Error::Other {
                context: ErrorContext::new("unsupported  bytes per pixel value").with_reason(format!("bpp: {bpp}")),
            });
        }
        debug!("Tight decoder using {bpp} bytes per pixel");

        let pixel_from_bytes_fn = match (
            source_pixel_format != display_pixel_format,
            bpp,
            source_pixel_format.big_endian,
        ) {
            (true, 4, true) => |source_pixel_format: &PixelFormat, display_pixel_format: &PixelFormat, bytes: &[u8]| {
                decode_pixel_from_bytes_scaled::<4, u32, BE>(
                    source_pixel_format,
                    display_pixel_format,
                    bytes.try_into().unwrap(),
                )
            },
            (true, 4, false) => {
                |source_pixel_format: &PixelFormat, display_pixel_format: &PixelFormat, bytes: &[u8]| {
                    decode_pixel_from_bytes_scaled::<4, u32, LE>(
                        source_pixel_format,
                        display_pixel_format,
                        bytes.try_into().unwrap(),
                    )
                }
            }
            (false, 4, true) => |source_pixel_format: &PixelFormat, _: &PixelFormat, bytes: &[u8]| {
                decode_pixel_from_bytes::<4, u32, BE>(source_pixel_format, bytes.try_into().unwrap())
            },
            (false, 4, false) => |source_pixel_format: &PixelFormat, _: &PixelFormat, bytes: &[u8]| {
                decode_pixel_from_bytes::<4, u32, LE>(source_pixel_format, bytes.try_into().unwrap())
            },
            (true, 2, true) => {
                |source_pixel_format: &PixelFormat, destination_pixel_format: &PixelFormat, bytes: &[u8]| {
                    decode_pixel_from_bytes_scaled::<2, u16, BE>(
                        source_pixel_format,
                        destination_pixel_format,
                        bytes.try_into().unwrap(),
                    )
                }
            }
            (true, 2, false) => {
                |source_pixel_format: &PixelFormat, destination_pixel_format: &PixelFormat, bytes: &[u8]| {
                    decode_pixel_from_bytes_scaled::<2, u16, LE>(
                        source_pixel_format,
                        destination_pixel_format,
                        bytes.try_into().unwrap(),
                    )
                }
            }
            (false, 2, true) => |source_pixel_format: &PixelFormat, _: &PixelFormat, bytes: &[u8]| {
                decode_pixel_from_bytes::<2, u16, BE>(source_pixel_format, bytes.try_into().unwrap())
            },
            (false, 2, false) => |source_pixel_format: &PixelFormat, _: &PixelFormat, bytes: &[u8]| {
                decode_pixel_from_bytes::<2, u16, LE>(source_pixel_format, bytes.try_into().unwrap())
            },
            // TPIXEL in use
            (_, _, true) => |source_pixel_format: &PixelFormat, _: &PixelFormat, bytes: &[u8]| -> RGB8 {
                decode_pixel_from_bytes::<4, u32, BE>(source_pixel_format, [bytes[0], bytes[1], bytes[2], 0])
            },
            (_, _, false) => |source_pixel_format: &PixelFormat, _: &PixelFormat, bytes: &[u8]| -> RGB8 {
                decode_pixel_from_bytes::<4, u32, LE>(source_pixel_format, [bytes[2], bytes[1], bytes[0], 0])
            },
        };

        Ok(Self {
            bpp,
            source_pixel_format,
            display_pixel_format,
            pixel_from_bytes_fn,
            decompressors: [
                Decompressor::new(zlib_config),
                Decompressor::new(zlib_config),
                Decompressor::new(zlib_config),
                Decompressor::new(zlib_config),
            ],
            zlib_buffer: Default::default(),
        })
    }

    /// Constructs a new [`TightDecoder`] with [`PixelFormat::BPP32_COMMON`] as a display pixel format.
    pub fn new(source_pixel_format: PixelFormat) -> Result<Self, Error> {
        Self::new_with_display_pixel_format(source_pixel_format, PixelFormat::BPP32_COMMON)
    }

    fn read_tight_data<'a>(
        &'a mut self,
        compressor_id: usize,
        src: &'a mut ReadCursor,
        expected_data_length: usize,
    ) -> Result<&'a [u8], Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > If the data size after applying the filter but before the compression is less than 12, then the data
        // > is sent as is, uncompressed. Four separate zlib streams (0..3) can be used and the decoder should
        // > read the actual stream id from the compression-control byte.
        let data = if expected_data_length < Tight::MIN_COMPRESSED_SIZE {
            ensure_size!(in: src, size: expected_data_length);
            src.read_slice(expected_data_length)
        } else {
            let compressed_size = Tight::read_size(src)?;
            ensure_size!(in: src, size: compressed_size);

            let compressed_data = src.read_slice(compressed_size);

            let decompressor = self.decompressors.get_mut(compressor_id).ok_or_else(|| Error::Other {
                context: ErrorContext::new("invalid compressor id")
                    .with_reason(format!("compressor id: {compressor_id}")),
            })?;

            self.zlib_buffer.clear();
            decompressor.decompress(compressed_data, &mut self.zlib_buffer)?;

            self.zlib_buffer.filled()
        };

        Ok(data)
    }

    fn handle_fill_compression(
        &self,
        src: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > If the compression type is FillCompression, then the only pixel value follows, in TPIXEL format.
        // > This value applies to all pixels of the rectangle.

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > In this case a TPIXEL is only 3 bytes long, where the first byte is the red component,
        // > the second byte is the green component, and the third byte is the blue component of the pixel color value.
        ensure_size!(in: src, size: self.bpp);
        let bytes = src.read_slice(self.bpp);
        let pixel = (self.pixel_from_bytes_fn)(&self.source_pixel_format, &self.display_pixel_format, bytes);
        framebuffer.fill_region_with_pixel(pixel, region);

        Ok(())
    }

    fn handle_jpeg_compression(
        &self,
        src: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > If the compression type is JpegCompression, the following data stream looks like this:
        // > No. of bytes 	Type 	    Description
        // >
        // > 1-3 		                length in compact representation
        // > length 	    U8 array 	jpeg-data
        // >
        // > The jpeg-data is a JFIF stream.
        let compressed_size = Tight::read_size(src)?;
        ensure_size!(in: src, size: compressed_size);

        let compressed = src.read_slice(compressed_size);
        let mut decoder = JpegDecoder::new(compressed);
        decoder.set_options(
            DecoderOptions::default()
                .set_max_height(framebuffer.height())
                .set_max_width(framebuffer.width())
                .set_byte_endian(zune_jpeg::zune_core::bit_depth::ByteEndian::LE)
                .jpeg_set_out_colorspace(ColorSpace::RGB),
        );

        let decoded = decoder.decode().map_err(|err| Error::Other {
            context: ErrorContext::new("JPEG decoding failed").with_reason(err.to_string()),
        })?;

        let pixel_from_bytes_fn = |_: &PixelFormat, _: &PixelFormat, bytes: &[u8]| -> RGB8 {
            RGB8 {
                r: bytes[0],
                g: bytes[1],
                b: bytes[2],
            }
        };

        let bpp = 3;
        draw_raw_pixels(
            &decoded,
            self.source_pixel_format,
            self.display_pixel_format,
            pixel_from_bytes_fn,
            bpp,
            region,
            framebuffer,
        )?;

        Ok(())
    }

    fn handle_png_compression(
        &self,
        src: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        let compressed_size = Tight::read_size(src)?;
        ensure_size!(in: src, size: compressed_size);

        let mut compressed = src.read_slice(compressed_size);
        let mut decoder = Decoder::new(&mut compressed);
        decoder.set_transformations(Transformations::ALPHA | Transformations::EXPAND);

        let mut reader = decoder.read_info().map_err(|err| Error::Other {
            context: ErrorContext::new("PngDecoder failed to read info").with_reason(format!("{err}")),
        })?;

        let output_buffer_len = reader.output_buffer_size();
        let mut buffer = vec![0; output_buffer_len];
        let info = reader.next_frame(&mut buffer).map_err(|err| Error::Other {
            context: ErrorContext::new("PngDecoder failed to read the next frame").with_reason(format!("{err}")),
        })?;
        buffer.truncate(info.buffer_size());

        let pixel_from_bytes_fn = |_: &PixelFormat, _: &PixelFormat, bytes: &[u8]| -> RGB8 {
            RGB8 {
                r: bytes[0],
                g: bytes[1],
                b: bytes[2],
            }
        };

        draw_raw_pixels(
            &buffer,
            self.source_pixel_format,
            self.display_pixel_format,
            pixel_from_bytes_fn,
            4,
            region,
            framebuffer,
        )?;

        Ok(())
    }

    fn handle_basic_compression(
        &mut self,
        filter: TightFilter,
        compressor_id: usize,
        src: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        match filter {
            TightFilter::Copy => {
                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
                // > When the CopyFilter is active, raw pixel values in TPIXEL format will be compressed.
                let expected_data_length = region.width * region.height * self.bpp;
                let pixel_from_bytes_fn = self.pixel_from_bytes_fn;
                let bpp = self.bpp;
                let source_pixel_format = self.source_pixel_format;
                let display_pixel_format = self.display_pixel_format;

                let raw_pixels = self.read_tight_data(compressor_id, src, expected_data_length)?;
                draw_raw_pixels(
                    raw_pixels,
                    source_pixel_format,
                    display_pixel_format,
                    pixel_from_bytes_fn,
                    bpp,
                    region,
                    framebuffer,
                )?;
            }
            TightFilter::Palette => {
                self.handler_palette_filter(compressor_id, src, region, framebuffer)?;
            }
            TightFilter::Gradient => {
                self.handle_gradient_filter(compressor_id, src, region, framebuffer)?;
            }
        }

        Ok(())
    }

    fn handler_palette_filter(
        &mut self,
        compressor_id: usize,
        src: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > The PaletteFilter converts true-color pixel data to indexed colors
        // > and a palette which can consist of 2..256 colors.

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > When the PaletteFilter is used, the palette is sent before the pixel data.
        // > The palette begins with an unsigned byte which value is the number of colors
        // > in the palette minus 1 (i.e. 1 means 2 colors, 255 means 256 colors in the palette).
        // > Then follows the palette itself which consist of pixel values in TPIXEL format.
        ensure_size!(in: src, size: 1);
        let mut palette_size = usize::from(src.read_u8());
        palette_size = palette_size.checked_add(1).ok_or(Error::Other {
            context: ErrorContext::new("palette size is more than usize can hold"),
        })?;

        if !(2..=256).contains(&palette_size) {
            return Err(Error::Other {
                context: ErrorContext::new("palette size is more than allowed").with_reason(format!(
                    "palette can consist of 2..256 colors, but found {palette_size}"
                )),
            });
        }

        let mut palette = Vec::with_capacity(palette_size);
        ensure_size!(in: src, size: palette_size * self.bpp);
        for _ in 0..palette_size {
            let bytes = src.read_slice(self.bpp);
            let pixel = (self.pixel_from_bytes_fn)(&self.source_pixel_format, &self.display_pixel_format, bytes);
            palette.push(pixel);
        }

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > If the number of colors is 2, then each pixel is encoded in 1 bit, otherwise 8 bits are used to encode one pixel.
        let indexes_length = if palette_size == 2 {
            ((region.width + 7) / 8) * region.height
        } else {
            region.width * region.height
        };

        let palette_indexes = self.read_tight_data(compressor_id, src, indexes_length)?;
        if !palette_indexes.is_empty() {
            draw_palette(palette_indexes, &palette, region, framebuffer)?;
        }

        Ok(())
    }

    fn handle_gradient_filter(
        &mut self,
        compressor_id: usize,
        src: &mut ReadCursor,
        region: Region,
        framebuffer: &mut Framebuffer,
    ) -> Result<(), Error> {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > The GradientFilter pre-processes pixel data with a simple algorithm which converts each color
        // > component to a difference between a "predicted" intensity and the actual intensity.
        // > Such a technique does not affect uncompressed data size, but helps to compress photo-like images better.
        let expected_data_length = region.width * region.height * self.bpp;
        let pixel_from_bytes_fn = self.pixel_from_bytes_fn;
        let source_pixel_format = self.source_pixel_format;
        let destination_pixel_format = self.display_pixel_format;
        let bpp = self.bpp;

        let mut prev_row = [RGB8::default(); TIGHT_MAX_SIZE];
        let mut this_row = [RGB8::default(); TIGHT_MAX_SIZE];
        let data = self.read_tight_data(compressor_id, src, expected_data_length)?;
        ensure_size!(in: data, size: expected_data_length);

        let mut pixels = vec![RGB8::default(); region.width * region.height];

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > Pseudo-code for converting intensities to differences follows:
        // > P[i,j] := V[i-1,j] + V[i,j-1] - V[i-1,j-1];
        // > if (P[i,j] < 0) then P[i,j] := 0;
        // > if (P[i,j] > MAX) then P[i,j] := MAX;
        // > D[i,j] := V[i,j] - P[i,j];
        // >
        // > Here V[i,j] is the intensity of a color component for a pixel at coordinates (i,j).
        // > MAX is the maximum intensity value for a color component.
        let mut pixel;
        for y in 0..region.height {
            // Special handling when x = 0.
            // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
            // > For pixels outside the current rectangle, V[i,j] is assumed to be zero (which is relevant for P[i,0] and P[0,j]).
            let tmp = pixel_from_bytes_fn(
                &source_pixel_format,
                &destination_pixel_format,
                &data[(y * region.width) * bpp..][..bpp],
            );
            pixel = wrapping_add_pixels(tmp, prev_row[0]);
            pixels[y * region.width] = pixel;
            this_row[0] = pixel;

            // Start from 1 since the case of x = 0 was handled above.
            for x in 1..region.width {
                let prev_first = RGB::<i16>::from(prev_row[x - 1]);
                let prev_second = RGB::<i16>::from(prev_row[x]);
                let est = (prev_second + RGB::<i16>::from(pixel) - prev_first).map(|c| c.clamp(0, 255) as u8);

                let tmp = pixel_from_bytes_fn(
                    &source_pixel_format,
                    &destination_pixel_format,
                    &data[(y * region.width + x) * bpp..][..bpp],
                );
                pixel = wrapping_add_pixels(tmp, est);

                this_row[x] = pixel;
                pixels[y * region.width + x] = pixel;
            }

            prev_row = this_row;
        }

        framebuffer.fill_region_with_pixels(Img::new(&pixels, region.width, region.height), region);

        return Ok(());

        fn wrapping_add_pixels(rhs: RGB8, lhs: RGB8) -> RGB8 {
            RGB8 {
                r: rhs.r.wrapping_add(lhs.r),
                g: rhs.g.wrapping_add(lhs.g),
                b: rhs.b.wrapping_add(lhs.b),
            }
        }
    }
}

impl PixelsDecoder for TightDecoder {
    fn decode(&mut self, raw_data: &[u8], region: Region, framebuffer: &mut Framebuffer) -> Result<(), Error> {
        validate_region(&region, framebuffer)?;

        let mut src = ReadCursor::new(raw_data);
        ensure_size!(in: src, size: 1);
        let compression_control = src.read_u8();

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding1
        // > The least significant four bits of the compression-control byte inform the client which zlib compression streams should be reset
        // > before decoding the rectangle. Each bit is independent and corresponds to a separate zlib stream that should be reset:
        // > Bit 	Description
        // > 0 	    Reset stream 0
        // > 1 	    Reset stream 1
        // > 2 	    Reset stream 2
        // > 3 	    Reset stream 3
        for (i, compressor) in self.decompressors.iter_mut().enumerate() {
            if compression_control & (1 << i) != 0 {
                compressor.reset(true);
            }
        }

        let tight_compression_type = TightCompressionMethod::try_from(compression_control)?;
        trace!(?tight_compression_type);
        match tight_compression_type {
            TightCompressionMethod::Fill => {
                self.handle_fill_compression(&mut src, region, framebuffer)?;
            }
            TightCompressionMethod::Jpeg => {
                self.handle_jpeg_compression(&mut src, region, framebuffer)?;
            }
            TightCompressionMethod::Png => {
                self.handle_png_compression(&mut src, region, framebuffer)?;
            }
            TightCompressionMethod::Basic => {
                let compressor_id = usize::from((compression_control & STREAM_ID_MASK) >> 4);

                // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
                // > If the compression type is BasicCompression and bit 6 (the read-filter-id bit) of
                // > the compression-control byte was set to 1, then the next (second) byte specifies filter-id which
                // > tells the decoder what filter type was used by the encoder to pre-process pixel data before the compression.
                // > If bit 6 of the compression-control byte is set to 0 (no filter-id byte), then the CopyFilter is used.
                let tight_filter = if (compression_control & Tight::FILTER_ID_MASK) != 0 {
                    ensure_size!(in: src, size: 1);
                    TightFilter::try_from(src.read_u8())?
                } else {
                    TightFilter::Copy
                };
                trace!(?tight_filter);
                self.handle_basic_compression(tight_filter, compressor_id, &mut src, region, framebuffer)?;
            }
        }

        Ok(())
    }
}

impl StaticName for TightDecoder {
    const NAME: &'static str = "TightDecoder";
}

fn draw_raw_pixels(
    raw_pixels: &[u8],
    source_pixel_format: PixelFormat,
    display_pixel_format: PixelFormat,
    pixel_from_bytes_fn: PixelsFromBytesFn,
    bpp: usize,
    region: Region,
    framebuffer: &mut Framebuffer,
) -> Result<(), Error> {
    if raw_pixels.is_empty() {
        return Ok(());
    }

    if raw_pixels.len() % bpp != 0 {
        return Err(Error::Other {
            context: ErrorContext::new("not internal amount of pixels"),
        });
    }

    let mut src = ReadCursor::new(raw_pixels);
    ensure_size!(name: "pixels data", in: src, size: region.height * region.width * bpp);

    let mut pixels = Vec::with_capacity(src.len() / bpp);
    while !src.is_empty() {
        let bytes = src.read_slice(bpp);
        let pixel = pixel_from_bytes_fn(&source_pixel_format, &display_pixel_format, bytes);
        pixels.push(pixel);
    }

    let pixels = Img::new(pixels.as_slice(), region.width, region.height);
    framebuffer.fill_region_with_pixels(pixels, region);

    Ok(())
}

fn draw_palette(
    palette_indexes: &[u8],
    palette: &[RGB8],
    region: Region,
    framebuffer: &mut Framebuffer,
) -> Result<(), Error> {
    let pixels = if palette.len() == 2 {
        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > If the number of colors is 2, then each pixel is encoded in 1 bit, otherwise 8 bits are used to encode one pixel.
        let binary_indexes_count = palette_indexes.len() * BITS_PER_BYTE;
        if binary_indexes_count < region.width * region.height {
            return Err(Error::Other {
                context: ErrorContext::new(
                    "binary palette indexes count is less than expected to fill the whole region",
                )
                .with_reason(format!(
                    "expected at least: {}, got: {}",
                    region.height * region.width,
                    binary_indexes_count
                )),
            });
        }

        let pixels_count = region.width * region.height;
        let mut pixels = Vec::with_capacity(pixels_count);
        let mut bit_reader = BitReader::new(palette_indexes);

        // https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#tight-encoding
        // > 1-bit encoding is performed such way that the most significant bits correspond to the leftmost pixels,
        // > and each row of pixels is aligned to the byte boundary.
        for _ in 0..region.height {
            for _ in 0..region.width {
                let index = bit_reader.read_u8(1).map_err(|err| Error::Other {
                    context: ErrorContext::new("BitReader failed to read palette index").with_reason(format!("{err}")),
                })?;

                let pixel = palette.get(usize::from(index)).ok_or_else(|| Error::Other {
                    context: ErrorContext::new("invalid palette index").with_reason(format!("palette index: {index}")),
                })?;
                pixels.push(*pixel);
            }

            bit_reader.align(1).map_err(|err| Error::Other {
                context: ErrorContext::new("BitReader failed to align").with_reason(format!("{err}")),
            })?;
        }

        pixels
    } else {
        if palette_indexes.len() != region.width * region.height {
            return Err(Error::Other {
                context: ErrorContext::new("unequal amount of pixels than expected from palette").with_reason(format!(
                    "expected: {}, got: {}",
                    region.height * region.width,
                    palette_indexes.len()
                )),
            });
        }

        let mut pixels = Vec::with_capacity(palette_indexes.len());
        for index in palette_indexes.iter().copied().map(usize::from) {
            let pixel = palette.get(index).ok_or_else(|| Error::Other {
                context: ErrorContext::new("invalid palette index").with_reason(format!("palette index: {index}")),
            })?;
            pixels.push(*pixel);
        }

        pixels
    };

    let pixels = Img::new(pixels.as_slice(), region.width, region.height);
    framebuffer.fill_region_with_pixels(pixels, region);

    Ok(())
}
