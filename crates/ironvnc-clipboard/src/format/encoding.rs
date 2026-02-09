use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read as _, Write as _};

use anyhow::Context as _;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use ironvnc_clipboard_types::ClipboardFormat;
use ironvnc_core::cast_int;

/// Decodes zlib stream with VNC format data.
///
/// # Errors
///
/// Returns an error if it fails to decompress the data.
pub fn decode_formats(
    format_flags: &BTreeSet<ClipboardFormat>,
    data: &[u8],
) -> anyhow::Result<BTreeMap<ClipboardFormat, Vec<u8>>> {
    let mut formats = BTreeMap::new();
    let mut decoder = ZlibDecoder::new(data);

    for format_flag in format_flags.iter() {
        let mut size_be = [0u8; 4];
        decoder
            .read_exact(&mut size_be)
            .context("failed to read format data size")?;
        let size = u32::from_be_bytes(size_be);

        let mut buf = vec![0u8; cast_int!(size, "decode_formats", "format data size")?];
        decoder.read_exact(&mut buf).context("failed to read format data")?;

        formats.insert(*format_flag, buf);
    }

    Ok(formats)
}

/// # Errors
///
/// Returns an error if it fails to compress the data.
pub fn compress_formats(formats: impl Iterator<Item = Vec<u8>>) -> anyhow::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), flate2::Compression::default());

    for data in formats {
        let size_u32: u32 = cast_int!(data.len(), "compress_formats", "format data size")?;

        encoder.write_all(&size_u32.to_be_bytes())?;
        encoder.write_all(&data)?;
    }

    Ok(encoder.finish()?)
}
