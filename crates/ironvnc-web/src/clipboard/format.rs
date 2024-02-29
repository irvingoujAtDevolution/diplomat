use std::collections::BTreeMap;

use ironvnc::rfc6143_pdu::clipboard::FormatsFlags;
use ironvnc_clipboard::format::FormatKind;

pub const MIME_TEXT: &str = "text/plain";
const MIME_HTML: &str = "text/html";
const MIME_PNG: &str = "image/png";

pub fn mime_to_format_kind(mime: &str) -> Option<FormatKind> {
    match mime {
        MIME_TEXT => Some(FormatKind::TextUtf8),
        MIME_HTML => Some(FormatKind::HtmlMime),
        MIME_PNG => Some(FormatKind::ImagePng),
        _ => None,
    }
}

pub fn format_kind_to_mime(kind: FormatKind) -> Option<&'static str> {
    match kind {
        FormatKind::TextUtf8 => Some(MIME_TEXT),
        FormatKind::HtmlMime => Some(MIME_HTML),
        FormatKind::ImagePng => Some(MIME_PNG),
        _ => None,
    }
}

/// Provides mapping of the available client formats (Cliprdr formats) to their VNC counterparts.
pub struct ClientFormatsMapping {
    mapping: BTreeMap<FormatsFlags, FormatKind>,
}

impl ClientFormatsMapping {
    /// Create new mapping from the available Cliprdr formats.
    pub fn new(source_formats: impl Iterator<Item = FormatKind>) -> Self {
        let mut mapping = BTreeMap::new();

        for format in source_formats {
            match format {
                FormatKind::TextUtf8 => {
                    mapping.insert(FormatsFlags::TEXT, format);
                }
                FormatKind::ImagePng => {
                    mapping.insert(FormatsFlags::DIB, format);
                }
                FormatKind::HtmlMime => {
                    mapping.insert(FormatsFlags::HTML, format);

                    let has_explicit_text = mapping
                        .get(&FormatsFlags::TEXT)
                        .map(|flags| *flags == FormatKind::TextUtf8)
                        .unwrap_or(false);

                    if !has_explicit_text {
                        mapping.insert(FormatsFlags::TEXT, format);
                    }
                }
                _ => { /* ignore unsupported formats */ }
            }
        }

        Self { mapping }
    }

    /// Get mapping for the specified VNC format.
    pub fn get(&self, format: FormatsFlags) -> Option<FormatKind> {
        self.mapping.get(&format).copied()
    }

    /// Get all VNC formats which could be built from the available Cliprdr formats.
    pub fn vnc_formats(&self) -> FormatsFlags {
        self.mapping
            .keys()
            .fold(FormatsFlags::empty(), |flags, &flag| flags | flag)
    }
}

pub struct ServerFormatsMapping {
    mapping: BTreeMap<FormatKind, FormatsFlags>,
}

impl ServerFormatsMapping {
    /// Create new mapping from the available VNC formats.
    pub fn new(formats: FormatsFlags) -> Self {
        let mut mapping = BTreeMap::new();

        for format in formats.iter() {
            match format {
                FormatsFlags::TEXT => {
                    // NOTE: Some VNC servers (e.g. UltraVNC) may send garbage in the text format, when
                    // RTF is present, therefore it is usually better to ignore text format in such
                    // cases.
                    if formats.contains(FormatsFlags::RTF) {
                        continue;
                    }

                    mapping.insert(FormatKind::TextUtf8, format);
                }
                FormatsFlags::DIB => {
                    mapping.insert(FormatKind::ImagePng, format);
                }
                FormatsFlags::HTML => {
                    mapping.insert(FormatKind::HtmlMime, format);

                    let has_explicit_text = mapping
                        .get(&FormatKind::TextUtf8)
                        .map(|flags| *flags == FormatsFlags::TEXT)
                        .unwrap_or(false);

                    if !has_explicit_text {
                        mapping.insert(FormatKind::TextUtf8, format);
                    }
                }
                _ => { /* ignore unsupported formats */ }
            }
        }

        ServerFormatsMapping { mapping }
    }

    pub fn format_kinds(&self) -> Vec<FormatKind> {
        self.mapping.keys().copied().collect()
    }

    /// Get mapping for the specified RDP format.
    pub fn get(&self, format: FormatKind) -> Option<FormatsFlags> {
        self.mapping.get(&format).copied()
    }
}
