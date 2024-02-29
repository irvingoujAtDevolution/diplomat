pub mod conversion;
pub mod encoding;

/// Represents an actual format data representation in encoded CLIPRDR buffer.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub enum FormatKind {
    TextUtf8,
    TextUtf16,
    ImageDib,
    ImageDibV5,
    ImagePng,
    HtmlWin,
    HtmlMime,
    Rtf,
}
