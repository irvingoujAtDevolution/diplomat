use ironrdp_cliprdr_format::bitmap::{dib_to_png, dibv5_to_png, png_to_cf_dib, png_to_cf_dibv5};
use ironrdp_cliprdr_format::html::{cf_html_to_plain_html, plain_html_to_cf_html};
use ironvnc_clipboard_types::ClipboardFormat;

use crate::format::FormatKind;
use crate::{utf8_to_utf16_lossy, utf16_to_utf8_lossy};

/// # Errors
///
/// Returns an error if the `data` is malformed or does not match the `source_kind` format.
pub fn convert_to_vnc(source_kind: FormatKind, target_kind: ClipboardFormat, data: &[u8]) -> anyhow::Result<Vec<u8>> {
    match source_kind {
        FormatKind::TextUtf8 => {
            // NOTE: Extended clipboard text messages are always null-terminated.
            let mut utf8 = data.to_vec();
            if utf8.last() != Some(&0) {
                utf8.push(0);
            }
            Ok(utf8)
        }
        FormatKind::TextUtf16 => {
            // NOTE: Extended clipboard text messages are always null-terminated.
            let utf8 = utf16_to_utf8_lossy(data, true)?;
            Ok(utf8)
        }
        FormatKind::ImageDib => {
            let png = dib_to_png(data)?;
            let dibv5 = png_to_cf_dibv5(&png)?;

            Ok(dibv5)
        }
        FormatKind::ImageDibV5 => Ok(data.to_vec()),
        FormatKind::ImagePng => {
            let dibv5 = png_to_cf_dibv5(data)?;
            Ok(dibv5)
        }
        FormatKind::HtmlWin => {
            if target_kind == ClipboardFormat::Text {
                let text = cf_html_to_plain_html(data)?;
                return convert_to_vnc(FormatKind::TextUtf8, target_kind, text.as_bytes());
            }

            Ok(data.to_vec())
        }
        FormatKind::HtmlMime => {
            if target_kind == ClipboardFormat::Text {
                return convert_to_vnc(FormatKind::TextUtf8, target_kind, data);
            }

            let text = String::from_utf8_lossy(data);
            let html = plain_html_to_cf_html(&text);
            Ok(html.into_bytes())
        }
        FormatKind::Rtf => Ok(data.to_vec()),
    }
}

/// # Errors
///
/// Returns an error if the `data` is malformed or does not match the `source_format` format.
pub fn convert_from_vnc(
    source_format: ClipboardFormat,
    target_kind: FormatKind,
    data: &[u8],
) -> anyhow::Result<Vec<u8>> {
    match target_kind {
        FormatKind::TextUtf8 => {
            // Synthesize plain text from HTML.
            if source_format == ClipboardFormat::HTML {
                let html = cf_html_to_plain_html(data)?;
                return Ok(html.as_bytes().to_vec());
            }

            Ok(data.to_vec())
        }
        FormatKind::TextUtf16 => {
            // Synthesize plain text from HTML.
            if source_format == ClipboardFormat::HTML {
                let html = cf_html_to_plain_html(data)?;
                let utf16 = utf8_to_utf16_lossy(html.as_bytes(), true)?;
                return Ok(utf16);
            }

            let utf16 = utf8_to_utf16_lossy(data, true)?;
            Ok(utf16)
        }
        FormatKind::ImageDib => {
            let png = dibv5_to_png(data)?;
            let dib = png_to_cf_dib(&png)?;
            Ok(dib)
        }
        FormatKind::ImageDibV5 => Ok(data.to_vec()),
        FormatKind::ImagePng => {
            let png = dibv5_to_png(data)?;
            Ok(png)
        }
        FormatKind::HtmlWin => Ok(data.to_vec()),
        FormatKind::HtmlMime => {
            let html = cf_html_to_plain_html(data)?;
            Ok(html.as_bytes().to_vec())
        }
        FormatKind::Rtf => Ok(data.to_vec()),
    }
}
