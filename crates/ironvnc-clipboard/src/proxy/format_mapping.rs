use std::collections::{BTreeMap, HashMap};

use ironrdp_cliprdr::pdu::{
    ClipboardFormat as RdpFormat, ClipboardFormatId as RdpFormatId, ClipboardFormatName as RdpFormatName,
};
use ironvnc_rfc6143_pdu::clipboard::FormatsFlags;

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
pub struct ClientFormat {
    pub kind: FormatKind,
    pub id: RdpFormatId,
}

impl ClientFormat {
    fn new(kind: FormatKind, id: RdpFormatId) -> Self {
        Self { kind, id }
    }
}

/// Represents an actual format data representation in encoded CLIPRDR buffer.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum FormatKind {
    TextUnicode,
    ImageDib,
    ImageDibV5,
    ImagePng,
    HtmlWin,
    HtmlMime,
    Rtf,
}

/// Provides mapping of the available client formats (Cliprdr formats) to their VNC counterparts.
pub struct ClientFormatsMapping {
    mapping: BTreeMap<FormatsFlags, ClientFormat>,
}

impl ClientFormatsMapping {
    /// Create new mapping from the available Cliprdr formats.
    pub fn from_rdp_formats(formats: &[RdpFormat]) -> Self {
        let mut mapping = BTreeMap::new();

        let register = |mapping: &mut BTreeMap<FormatsFlags, ClientFormat>,
                        source_rdp_id: RdpFormatId,
                        target_kind: FormatKind,
                        target_vnc_id: FormatsFlags| {
            mapping.insert(target_vnc_id, ClientFormat::new(target_kind, source_rdp_id));
        };

        for format in formats {
            let name = format.name().map(|name| name.value());

            match format.id() {
                RdpFormatId::CF_UNICODETEXT => {
                    register(
                        &mut mapping,
                        RdpFormatId::CF_UNICODETEXT,
                        FormatKind::TextUnicode,
                        FormatsFlags::TEXT,
                    );
                }
                RdpFormatId::CF_DIBV5 => {
                    // DIBV5 does not require conversion at all, therefore it takes priority over
                    // any previously registered `FormatsFlags::DIB` format mapping.
                    register(
                        &mut mapping,
                        RdpFormatId::CF_DIBV5,
                        FormatKind::ImageDibV5,
                        FormatsFlags::DIB,
                    );
                }
                RdpFormatId::CF_DIB => {
                    // DIB -> DIBV5 conversion currently is very costly (DIB -> PNG -> DIBV5)
                    // because lack of DIB -> DIBV5 conversion in `ironrdp-cliprdr-format` crate,
                    // therefore `ImagePng` takes priority over `ImageDib`.
                    let is_source_inferior = mapping
                        .get(&FormatsFlags::DIB)
                        .map(|source| source.kind == FormatKind::ImageDibV5 || source.kind == FormatKind::ImagePng)
                        .unwrap_or(false);

                    if is_source_inferior {
                        continue;
                    }

                    register(
                        &mut mapping,
                        RdpFormatId::CF_DIB,
                        FormatKind::ImageDib,
                        FormatsFlags::DIB,
                    );
                }
                id if name == Some(FORMAT_WIN_HTML_NAME) => {
                    // WinHTML does not require conversion at all, therefore it takes priority over
                    // any previously registered `FormatsFlags::HTML` format mapping.
                    register(&mut mapping, id, FormatKind::HtmlWin, FormatsFlags::HTML);
                }
                id if name == Some(FORMAT_MIME_HTML_NAME) => {
                    let is_source_inferior = mapping
                        .get(&FormatsFlags::HTML)
                        .map(|source| source.kind == FormatKind::HtmlWin)
                        .unwrap_or(false);

                    if is_source_inferior {
                        continue;
                    }

                    register(&mut mapping, id, FormatKind::HtmlMime, FormatsFlags::HTML);
                }
                id if name == Some(FORMAT_PNG_NAME) || name == Some(FORMAT_MIME_PNG_NAME) => {
                    let is_source_inferior = mapping
                        .get(&FormatsFlags::DIB)
                        .map(|source| source.kind == FormatKind::ImageDibV5)
                        .unwrap_or(false);

                    if is_source_inferior {
                        continue;
                    }

                    register(&mut mapping, id, FormatKind::ImagePng, FormatsFlags::DIB);
                }
                id if name == Some(FORMAT_RTF_NAME) => {
                    register(&mut mapping, id, FormatKind::Rtf, FormatsFlags::RTF);
                }
                _ => {
                    // Unsupported format.
                }
            }
        }

        Self { mapping }
    }

    /// Get mapping for the specified VNC format.
    pub fn get(&self, format: FormatsFlags) -> Option<&ClientFormat> {
        self.mapping.get(&format)
    }

    /// Get all VNC formats which could be built from the available Cliprdr formats.
    pub fn vnc_formats(&self) -> FormatsFlags {
        self.mapping
            .keys()
            .fold(FormatsFlags::empty(), |flags, &flag| flags | flag)
    }
}

/// Provides mapping of the available server formats (VNC formats) to their Cliprdr counterparts.
#[derive(Clone, Copy)]
pub struct ServerFormat {
    pub target_kind: FormatKind,
    pub source_format: FormatsFlags,
}

impl ServerFormat {
    fn new(target_kind: FormatKind, source_kind: FormatsFlags) -> Self {
        Self {
            target_kind,
            source_format: source_kind,
        }
    }
}

pub struct ServerFormatsMapping {
    // TODO(@pacmancoder): Use BTreeMap instead of HashMap to preserve order of formats
    // (ironrdp-cliprdr update needed).
    mapping: HashMap<RdpFormatId, ServerFormat>,
}

impl ServerFormatsMapping {
    /// Create new mapping from the available VNC formats.
    pub fn from_vnc_formats(formats: FormatsFlags) -> Self {
        let mut mapping = HashMap::new();

        let register = |mapping: &mut HashMap<RdpFormatId, ServerFormat>,
                        source_vnc_id: FormatsFlags,
                        target_kind: FormatKind,
                        target_rdp_id: RdpFormatId| {
            mapping.insert(target_rdp_id, ServerFormat::new(target_kind, source_vnc_id));
        };

        for format in formats.iter() {
            if format == FormatsFlags::TEXT {
                // NOTE: Some VNC servers (e.g. UltraVNC) may send garbage in the text format, when
                // RTF is present, therefore it is usually better to ignore text format in such
                // cases.
                if formats.contains(FormatsFlags::RTF) {
                    continue;
                }

                register(
                    &mut mapping,
                    FormatsFlags::TEXT,
                    FormatKind::TextUnicode,
                    RdpFormatId::CF_UNICODETEXT,
                );
            } else if format == FormatsFlags::DIB {
                register(
                    &mut mapping,
                    FormatsFlags::DIB,
                    FormatKind::ImageDib,
                    RdpFormatId::CF_DIB,
                );
                register(
                    &mut mapping,
                    FormatsFlags::DIB,
                    FormatKind::ImageDibV5,
                    RdpFormatId::CF_DIBV5,
                );
                register(&mut mapping, FormatsFlags::DIB, FormatKind::ImagePng, FORMAT_PNG_ID);
                register(
                    &mut mapping,
                    FormatsFlags::DIB,
                    FormatKind::ImagePng,
                    FORMAT_MIME_PNG_ID,
                );
            } else if format == FormatsFlags::HTML {
                register(
                    &mut mapping,
                    FormatsFlags::HTML,
                    FormatKind::HtmlWin,
                    FORMAT_WIN_HTML_ID,
                );
                register(
                    &mut mapping,
                    FormatsFlags::HTML,
                    FormatKind::HtmlMime,
                    FORMAT_MIME_HTML_ID,
                );

                // We could easily represent HTML as text if requested by the cliprdr.
                if !mapping.contains_key(&RdpFormatId::CF_UNICODETEXT) {
                    register(
                        &mut mapping,
                        FormatsFlags::HTML,
                        FormatKind::TextUnicode,
                        RdpFormatId::CF_UNICODETEXT,
                    );
                }
            } else if format == FormatsFlags::RTF {
                register(&mut mapping, FormatsFlags::RTF, FormatKind::Rtf, FORMAT_RTF_ID);
            }
        }

        ServerFormatsMapping { mapping }
    }

    /// Get all RDP formats which could be built from the available VNC formats.
    pub fn rdp_formats(&self) -> Vec<RdpFormat> {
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
    pub fn get(&self, format: RdpFormatId) -> Option<&ServerFormat> {
        self.mapping.get(&format)
    }
}
