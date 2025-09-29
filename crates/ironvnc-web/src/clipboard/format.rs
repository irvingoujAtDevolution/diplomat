use std::collections::{BTreeMap, BTreeSet};

use ironvnc_clipboard::format::FormatKind;
use ironvnc_clipboard_types::ClipboardFormat;

pub(super) const MIME_TEXT: &str = "text/plain";
const MIME_HTML: &str = "text/html";
const MIME_PNG: &str = "image/png";

pub(super) fn mime_to_format_kind(mime: &str) -> Option<FormatKind> {
    match mime {
        MIME_TEXT => Some(FormatKind::TextUtf8),
        MIME_HTML => Some(FormatKind::HtmlMime),
        MIME_PNG => Some(FormatKind::ImagePng),
        _ => None,
    }
}

pub(super) fn format_kind_to_mime(kind: FormatKind) -> Option<&'static str> {
    match kind {
        FormatKind::TextUtf8 => Some(MIME_TEXT),
        FormatKind::HtmlMime => Some(MIME_HTML),
        FormatKind::ImagePng => Some(MIME_PNG),
        _ => None,
    }
}

/// Provides mapping of the available client formats (Cliprdr formats) to their VNC counterparts.
pub(super) struct ClientFormatsMapping {
    mapping: BTreeMap<ClipboardFormat, FormatKind>,
}

impl ClientFormatsMapping {
    /// Create new mapping from the available Cliprdr formats.
    pub(super) fn new(source_formats: impl Iterator<Item = FormatKind>) -> Self {
        let mut mapping = BTreeMap::new();

        for format in source_formats {
            match format {
                FormatKind::TextUtf8 => {
                    mapping.insert(ClipboardFormat::Text, format);
                }
                FormatKind::ImagePng => {
                    mapping.insert(ClipboardFormat::DIB, format);
                }
                FormatKind::HtmlMime => {
                    mapping.insert(ClipboardFormat::HTML, format);

                    let has_explicit_text = mapping
                        .get(&ClipboardFormat::Text)
                        .map(|flags| *flags == FormatKind::TextUtf8)
                        .unwrap_or(false);

                    if !has_explicit_text {
                        mapping.insert(ClipboardFormat::Text, format);
                    }
                }
                _ => { /* ignore unsupported formats */ }
            }
        }

        Self { mapping }
    }

    /// Get mapping for the specified VNC format.
    pub(super) fn get(&self, format: ClipboardFormat) -> Option<FormatKind> {
        self.mapping.get(&format).copied()
    }

    /// Get all VNC formats which could be built from the available Cliprdr formats.
    pub(super) fn vnc_formats(&self) -> BTreeSet<ClipboardFormat> {
        self.mapping.keys().copied().collect()
    }
}

pub(super) struct ServerFormatsMapping {
    mapping: BTreeMap<FormatKind, ClipboardFormat>,
}

impl ServerFormatsMapping {
    /// Create new mapping from the available VNC formats.
    pub(super) fn new(formats: BTreeSet<ClipboardFormat>) -> Self {
        let mut mapping = BTreeMap::new();

        for format in formats.iter() {
            match format {
                ClipboardFormat::Text => {
                    // NOTE: Some VNC servers (e.g. UltraVNC) may send garbage in the text format, when
                    // RTF is present, therefore it is usually better to ignore text format in such
                    // cases.
                    if formats.contains(&ClipboardFormat::RTF) {
                        continue;
                    }

                    mapping.insert(FormatKind::TextUtf8, *format);
                }
                ClipboardFormat::DIB => {
                    mapping.insert(FormatKind::ImagePng, *format);
                }
                ClipboardFormat::HTML => {
                    mapping.insert(FormatKind::HtmlMime, *format);

                    let has_explicit_text = mapping
                        .get(&FormatKind::TextUtf8)
                        .map(|flags| *flags == ClipboardFormat::Text)
                        .unwrap_or(false);

                    if !has_explicit_text {
                        mapping.insert(FormatKind::TextUtf8, *format);
                    }
                }
                _ => { /* ignore unsupported formats */ }
            }
        }

        ServerFormatsMapping { mapping }
    }

    pub(super) fn format_kinds(&self) -> Vec<FormatKind> {
        self.mapping.keys().copied().collect()
    }

    /// Get mapping for the specified RDP format.
    pub(super) fn get(&self, format: FormatKind) -> Option<ClipboardFormat> {
        self.mapping.get(&format).copied()
    }
}
