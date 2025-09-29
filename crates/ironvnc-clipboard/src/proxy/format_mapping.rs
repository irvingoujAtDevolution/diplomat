use std::collections::{BTreeMap, BTreeSet, HashMap};

use ironrdp_cliprdr::pdu::{
    ClipboardFormat as RdpFormat, ClipboardFormatId as RdpFormatId, ClipboardFormatName as RdpFormatName,
};
use ironvnc_clipboard_types::ClipboardFormat;

use crate::format::FormatKind;

const FORMAT_WIN_HTML_ID: RdpFormatId = RdpFormatId(0xC001);
const FORMAT_MIME_HTML_ID: RdpFormatId = RdpFormatId(0xC002);
const FORMAT_PNG_ID: RdpFormatId = RdpFormatId(0xC003);
const FORMAT_MIME_PNG_ID: RdpFormatId = RdpFormatId(0xC004);
const FORMAT_RTF_ID: RdpFormatId = RdpFormatId(0xC005);

const FORMAT_WIN_HTML_NAME: &str = "HTML Format";
const FORMAT_MIME_HTML_NAME: &str = "text/html";
const FORMAT_PNG_NAME: &str = "PNG";
const FORMAT_MIME_PNG_NAME: &str = "image/png";
const FORMAT_RTF_NAME: &str = "Rich Text Format";

#[derive(Clone, Copy)]
pub(super) struct ClientFormat {
    pub kind: FormatKind,
    pub id: RdpFormatId,
}

impl ClientFormat {
    fn new(kind: FormatKind, id: RdpFormatId) -> Self {
        Self { kind, id }
    }
}

/// Provides mapping of the available client formats (Cliprdr formats) to their VNC counterparts.
pub(super) struct ClientFormatsMapping {
    mapping: BTreeMap<ClipboardFormat, ClientFormat>,
}

impl ClientFormatsMapping {
    /// Create new mapping from the available Cliprdr formats.
    pub(super) fn from_rdp_formats(formats: &[RdpFormat]) -> Self {
        let mut mapping = BTreeMap::new();

        let register = |mapping: &mut BTreeMap<ClipboardFormat, ClientFormat>,
                        source_rdp_id: RdpFormatId,
                        target_kind: FormatKind,
                        target_vnc_id: ClipboardFormat| {
            mapping.insert(target_vnc_id, ClientFormat::new(target_kind, source_rdp_id));
        };

        for format in formats {
            let name = format.name().map(|name| name.value());

            match format.id() {
                RdpFormatId::CF_UNICODETEXT => {
                    register(
                        &mut mapping,
                        RdpFormatId::CF_UNICODETEXT,
                        FormatKind::TextUtf16,
                        ClipboardFormat::Text,
                    );
                }
                RdpFormatId::CF_DIBV5 => {
                    // DIBV5 does not require conversion at all, therefore it takes priority over
                    // any previously registered `FormatsFlags::DIB` format mapping.
                    register(
                        &mut mapping,
                        RdpFormatId::CF_DIBV5,
                        FormatKind::ImageDibV5,
                        ClipboardFormat::DIB,
                    );
                }
                RdpFormatId::CF_DIB => {
                    // DIB -> DIBV5 conversion currently is very costly (DIB -> PNG -> DIBV5)
                    // because lack of DIB -> DIBV5 conversion in `ironrdp-cliprdr-format` crate,
                    // therefore `ImagePng` takes priority over `ImageDib`.
                    let is_source_inferior = mapping
                        .get(&ClipboardFormat::DIB)
                        .map(|source| source.kind == FormatKind::ImageDibV5 || source.kind == FormatKind::ImagePng)
                        .unwrap_or(false);

                    if is_source_inferior {
                        continue;
                    }

                    register(
                        &mut mapping,
                        RdpFormatId::CF_DIB,
                        FormatKind::ImageDib,
                        ClipboardFormat::DIB,
                    );
                }
                id if name == Some(FORMAT_WIN_HTML_NAME) => {
                    // WinHTML does not require conversion at all, therefore it takes priority over
                    // any previously registered `FormatsFlags::HTML` format mapping.
                    register(&mut mapping, id, FormatKind::HtmlWin, ClipboardFormat::HTML);
                }
                id if name == Some(FORMAT_MIME_HTML_NAME) => {
                    let is_source_inferior = mapping
                        .get(&ClipboardFormat::HTML)
                        .map(|source| source.kind == FormatKind::HtmlWin)
                        .unwrap_or(false);

                    if is_source_inferior {
                        continue;
                    }

                    register(&mut mapping, id, FormatKind::HtmlMime, ClipboardFormat::HTML);
                }
                id if name == Some(FORMAT_PNG_NAME) || name == Some(FORMAT_MIME_PNG_NAME) => {
                    let is_source_inferior = mapping
                        .get(&ClipboardFormat::DIB)
                        .map(|source| source.kind == FormatKind::ImageDibV5)
                        .unwrap_or(false);

                    if is_source_inferior {
                        continue;
                    }

                    register(&mut mapping, id, FormatKind::ImagePng, ClipboardFormat::DIB);
                }
                id if name == Some(FORMAT_RTF_NAME) => {
                    register(&mut mapping, id, FormatKind::Rtf, ClipboardFormat::RTF);
                }
                _ => {
                    // Unsupported format.
                }
            }
        }

        Self { mapping }
    }

    /// Get mapping for the specified VNC format.
    pub(super) fn get(&self, format: ClipboardFormat) -> Option<&ClientFormat> {
        self.mapping.get(&format)
    }

    /// Get all VNC formats which could be built from the available Cliprdr formats.
    pub(super) fn vnc_formats(&self) -> BTreeSet<ClipboardFormat> {
        self.mapping.keys().copied().collect()
    }
}

/// Provides mapping of the available server formats (VNC formats) to their Cliprdr counterparts.
#[derive(Clone, Copy)]
pub(super) struct ServerFormat {
    pub target_kind: FormatKind,
    pub source_format: ClipboardFormat,
}

impl ServerFormat {
    fn new(target_kind: FormatKind, source_kind: ClipboardFormat) -> Self {
        Self {
            target_kind,
            source_format: source_kind,
        }
    }
}

pub(super) struct ServerFormatsMapping {
    // TODO(@pacmancoder): Use BTreeMap instead of HashMap to preserve order of formats
    // (ironrdp-cliprdr update needed).
    mapping: HashMap<RdpFormatId, ServerFormat>,
}

impl ServerFormatsMapping {
    /// Create new mapping from the available VNC formats.
    pub(super) fn from_vnc_formats(formats: &BTreeSet<ClipboardFormat>) -> Self {
        let mut mapping = HashMap::new();

        let register = |mapping: &mut HashMap<RdpFormatId, ServerFormat>,
                        source_vnc_id: ClipboardFormat,
                        target_kind: FormatKind,
                        target_rdp_id: RdpFormatId| {
            mapping.insert(target_rdp_id, ServerFormat::new(target_kind, source_vnc_id));
        };

        for format in formats.iter() {
            if *format == ClipboardFormat::Text {
                // NOTE: Some VNC servers (e.g. UltraVNC) may send garbage in the text format, when
                // RTF is present, therefore it is usually better to ignore text format in such
                // cases.
                if formats.contains(&ClipboardFormat::RTF) {
                    continue;
                }

                register(
                    &mut mapping,
                    ClipboardFormat::Text,
                    FormatKind::TextUtf16,
                    RdpFormatId::CF_UNICODETEXT,
                );
            } else if *format == ClipboardFormat::DIB {
                register(
                    &mut mapping,
                    ClipboardFormat::DIB,
                    FormatKind::ImageDib,
                    RdpFormatId::CF_DIB,
                );
                register(
                    &mut mapping,
                    ClipboardFormat::DIB,
                    FormatKind::ImageDibV5,
                    RdpFormatId::CF_DIBV5,
                );
                register(&mut mapping, ClipboardFormat::DIB, FormatKind::ImagePng, FORMAT_PNG_ID);
                register(
                    &mut mapping,
                    ClipboardFormat::DIB,
                    FormatKind::ImagePng,
                    FORMAT_MIME_PNG_ID,
                );
            } else if *format == ClipboardFormat::HTML {
                register(
                    &mut mapping,
                    ClipboardFormat::HTML,
                    FormatKind::HtmlWin,
                    FORMAT_WIN_HTML_ID,
                );
                register(
                    &mut mapping,
                    ClipboardFormat::HTML,
                    FormatKind::HtmlMime,
                    FORMAT_MIME_HTML_ID,
                );

                // We could easily represent HTML as text if requested by the cliprdr.
                if !mapping.contains_key(&RdpFormatId::CF_UNICODETEXT) {
                    register(
                        &mut mapping,
                        ClipboardFormat::HTML,
                        FormatKind::TextUtf16,
                        RdpFormatId::CF_UNICODETEXT,
                    );
                }
            } else if *format == ClipboardFormat::RTF {
                register(&mut mapping, ClipboardFormat::RTF, FormatKind::Rtf, FORMAT_RTF_ID);
            }
        }

        ServerFormatsMapping { mapping }
    }

    /// Get all RDP formats which could be built from the available VNC formats.
    pub(super) fn rdp_formats(&self) -> Vec<RdpFormat> {
        self.mapping
            .keys()
            .copied()
            .filter_map(|id| {
                let format = match id {
                    RdpFormatId::CF_UNICODETEXT => RdpFormat::new(RdpFormatId::CF_UNICODETEXT),
                    RdpFormatId::CF_DIBV5 => RdpFormat::new(RdpFormatId::CF_DIBV5),
                    RdpFormatId::CF_DIB => RdpFormat::new(RdpFormatId::CF_DIB),
                    FORMAT_WIN_HTML_ID => RdpFormat::new(id).with_name(RdpFormatName::new_static(FORMAT_WIN_HTML_NAME)),
                    FORMAT_MIME_HTML_ID => {
                        RdpFormat::new(id).with_name(RdpFormatName::new_static(FORMAT_MIME_HTML_NAME))
                    }
                    FORMAT_PNG_ID => RdpFormat::new(id).with_name(RdpFormatName::new_static(FORMAT_PNG_NAME)),
                    FORMAT_MIME_PNG_ID => RdpFormat::new(id).with_name(RdpFormatName::new_static(FORMAT_MIME_PNG_NAME)),
                    FORMAT_RTF_ID => RdpFormat::new(id).with_name(RdpFormatName::new_static(FORMAT_RTF_NAME)),
                    _ => {
                        // Unsupported format
                        return None;
                    }
                };

                Some(format)
            })
            .collect()
    }

    /// Get mapping for the specified RDP format.
    pub(super) fn get(&self, format: RdpFormatId) -> Option<&ServerFormat> {
        self.mapping.get(&format)
    }
}
