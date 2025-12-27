use alloc::format;
use alloc::vec::Vec;

use ironvnc_core::{
    BodyFindLength, Decode, DecodeBody, Encode, EncodeBody, Error, ErrorContext, FindLength, Hint, IntoOwned, Padding,
    ReadCursor, StaticHint, StaticName as _, TypeTag, VncSlice, VncStr, VncString, WriteCursor, cast_length,
    check_body_fixed_part_size, check_fixed_part_size, check_size, ensure_body_fixed_part_size, ensure_fixed_part_size,
    ensure_size, impl_pdu_borrowing, impl_pdu_pod,
};

#[derive(Debug, Clone, Copy)]
pub enum ArdClipboardHint {
    SendClipboard,
    Flavor,
    Item,
    Data,
    ServerResponse,
    RequestClipboard,
    AutoPasteboard,
}

impl Hint for ArdClipboardHint {
    fn as_str(&self) -> &'static str {
        match &self {
            ArdClipboardHint::SendClipboard => "ArdSendClipboard",
            ArdClipboardHint::Flavor => "ArdClipboardFlavor",
            ArdClipboardHint::Item => "ArdClipboardItem",
            ArdClipboardHint::Data => "ArdClipboardData",
            ArdClipboardHint::ServerResponse => "ArdServerClipboardResponse",
            ArdClipboardHint::RequestClipboard => "ArdRequestClipboard",
            ArdClipboardHint::AutoPasteboard => "ArdAutoPasteboard",
        }
    }
}

/// ARD-specific message for clipboard sent by the client.
///
/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/include/freevnc/ard.h#L451-L464

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdSendClipboard<'a> {
    pub promised: bool,
    pub uncompressed_size: u32,
    pub compressed_data: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdSendClipboard, OwnedArdClipboard);

impl StaticHint for ArdSendClipboard<'_> {
    const HINT: &'static dyn Hint = &ArdClipboardHint::SendClipboard;
}

impl TypeTag for ArdSendClipboard<'_> {
    const MESSAGE_TYPE: u8 = 31;
}

impl BodyFindLength for ArdSendClipboard<'_> {
    const BODY_FIXED_PART_SIZE: usize =  1 /* padding */ + 1 /* promised */ + 5 /* reserved */ + 4 /* uncompressed size */ + 4 /* compressed size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        Padding::<1>::read(&mut src);

        let _promised = src.read_u8();
        let _reserved1 = src.read_u8();
        let _reserved2 = src.read_u32();

        let _uncompressed_size = src.read_u32();
        let compressed_size: usize = cast_length!(src.read_u32(), "compressed size")?;

        let Some(body_length) = Self::BODY_FIXED_PART_SIZE.checked_add(compressed_size) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "body_length",
            });
        };
        Ok(Some(body_length))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for ArdSendClipboard<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let promised = src.read_u8() != 0;
        let _reserved1 = src.read_u8();
        let _reserved2 = src.read_u32();

        let uncompressed_size = src.read_u32();

        let compressed_size: usize = cast_length!(src.read_u32(), "compressed data size")?;
        ensure_size!(in: src, size: compressed_size);
        let compressed_data = VncSlice::from_slice(src.read_slice(compressed_size));

        Ok(Self {
            promised,
            uncompressed_size,
            compressed_data,
        })
    }
}

impl EncodeBody for ArdSendClipboard<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u8(u8::from(self.promised));
        dst.write_u8(0); // reserved1
        dst.write_u32(0); // reserved2

        dst.write_u32(self.uncompressed_size);
        dst.write_u32(cast_length!(self.compressed_data.len(), "compressed data size")?);

        dst.write_slice(self.compressed_data.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.compressed_data.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl IntoOwned for ArdSendClipboard<'_> {
    type Owned = OwnedArdClipboard;

    fn into_owned(self) -> Self::Owned {
        OwnedArdClipboard {
            promised: self.promised,
            uncompressed_size: self.uncompressed_size,
            compressed_data: self.compressed_data.into_owned(),
        }
    }
}

/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/include/freevnc/ard.h#L122-L127
#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdClipboardData<'a> {
    pub items: Vec<ArdClipboardItem<'a>>,
}

impl_pdu_borrowing!(ArdClipboardData, OwnedArdClipboardData);

impl StaticHint for ArdClipboardData<'_> {
    const HINT: &'static dyn Hint = &ArdClipboardHint::Data;
}

impl FindLength for ArdClipboardData<'_> {
    const FIXED_PART_SIZE: usize = 4 /* items count */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        let items_count = src.read_u32();

        let mut additional = 0usize;
        for _ in 0..items_count {
            let item_size = match ArdClipboardItem::find_frame_length(src.remaining()) {
                Ok(Some(item_size)) => item_size,
                Ok(None) => return Ok(None),
                Err(err) => return Err(err),
            };

            src.advance(item_size);
            let Some(tmp) = additional.checked_add(item_size) else {
                return Err(Error::FieldTooBig {
                    name: Self::NAME,
                    field: "additional",
                });
            };
            additional = tmp;
        }

        let Some(frame_length) = Self::FIXED_PART_SIZE.checked_add(additional) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            });
        };
        Ok(Some(frame_length))
    }
}

impl<'a, 'de: 'a> Decode<'de> for ArdClipboardData<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let items_count: usize = cast_length!(src.read_u32(), "items count")?;
        let Some(items_size) = ArdClipboardItem::FIXED_PART_SIZE.checked_mul(items_count) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "items_size",
            });
        };
        ensure_size!(in: src, size: items_size);

        let mut items = Vec::with_capacity(items_count);
        for _ in 0..items_count {
            let item = ArdClipboardItem::decode_cursor(src)?;
            items.push(item);
        }

        Ok(Self { items })
    }
}

impl Encode for ArdClipboardData<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32(cast_length!(self.items.len(), "items count")?);

        for item in self.items.iter() {
            item.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let mut item_size = 0usize;
        for item in self.items.iter() {
            item_size = item_size.saturating_add(item.frame_length());
        }
        let frame_length = Self::FIXED_PART_SIZE.saturating_add(item_size);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for ArdClipboardData<'_> {
    type Owned = OwnedArdClipboardData;

    fn into_owned(self) -> Self::Owned {
        OwnedArdClipboardData {
            items: self.items.into_iter().map(ArdClipboardItem::into_owned).collect(),
        }
    }
}

/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/include/freevnc/ard.h#L111-L120
#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdClipboardItem<'a> {
    pub identifier: VncStr<'a>,
    pub flavor_flags: u32,
    pub flavors: Vec<ArdClipboardFlavor<'a>>,
    pub flavor_data: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdClipboardItem, OwnedArdClipboardItem);

impl StaticHint for ArdClipboardItem<'_> {
    const HINT: &'static dyn Hint = &ArdClipboardHint::Item;
}

impl FindLength for ArdClipboardItem<'_> {
    const FIXED_PART_SIZE: usize = 4 /* identifier length */ + 4 /* flavor flags */ + 4 /* flavors count */ + 4 /* flavor data size */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        let identifier_length: usize = cast_length!(src.read_u32(), "identifier length")?;
        check_size!(in: src, size: identifier_length);

        let _identifier = src.read_slice(identifier_length);

        check_size!(in: src, size: 4);
        let _flavor_flags = src.read_u32();

        check_size!(in: src, size: 4);
        let flavors_count = src.read_u32();

        for _ in 0..flavors_count {
            match ArdClipboardFlavor::decode_cursor(&mut src) {
                Ok(_) => {}
                Err(Error::NotEnoughBytes { .. }) => return Ok(None),
                Err(err) => return Err(err),
            }
        }

        check_size!(in: src, size: 4);
        let flavor_data_size: usize = cast_length!(src.read_u32(), "flavor data size")?;
        let Some(frame_length) = src.pos().checked_add(flavor_data_size) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            });
        };
        Ok(Some(frame_length))
    }
}

impl<'a, 'de: 'a> Decode<'de> for ArdClipboardItem<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let identifier_length: usize = cast_length!(src.read_u32(), "identifier length")?;
        ensure_size!(in: src, size: identifier_length);

        let identifier = VncStr::from_slice(src.read_slice(identifier_length));

        ensure_size!(in: src, size: 4);
        let flavor_flags = src.read_u32();

        ensure_size!(in: src, size: 4);
        let flavors_count: usize = cast_length!(src.read_u32(), "flavors count")?;

        let Some(flavors_size) = ArdClipboardFlavor::FIXED_PART_SIZE.checked_mul(flavors_count) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "flavors_size",
            });
        };
        ensure_size!(in: src, size: flavors_size);
        let mut flavors = Vec::with_capacity(flavors_count);

        for _ in 0..flavors_count {
            let flavor = ArdClipboardFlavor::decode_cursor(src)?;
            flavors.push(flavor);
        }

        ensure_size!(in: src, size: 4);
        let flavor_data_size: usize = cast_length!(src.read_u32(), "flavor data size")?;

        ensure_size!(in: src, size: flavor_data_size);
        let flavor_data = VncSlice::from_slice(src.read_slice(flavor_data_size));

        Ok(Self {
            identifier,
            flavor_flags,
            flavors,
            flavor_data,
        })
    }
}

impl Encode for ArdClipboardItem<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32(cast_length!(self.identifier.len(), "identifier length")?);
        dst.write_slice(self.identifier.as_bytes());

        dst.write_u32(self.flavor_flags);
        dst.write_u32(cast_length!(self.flavors.len(), "flavors count")?);

        for flavor in self.flavors.iter() {
            flavor.encode_cursor(dst)?;
        }

        dst.write_u32(cast_length!(self.flavor_data.len(), "flavor data length")?);
        dst.write_slice(self.flavor_data.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let mut flavors_size = 0usize;
        for flavor in self.flavors.iter() {
            flavors_size = flavors_size.saturating_add(flavor.frame_length());
        }

        let frame_length = Self::FIXED_PART_SIZE
            .saturating_add(self.identifier.len())
            .saturating_add(self.flavor_data.len())
            .saturating_add(flavors_size);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for ArdClipboardItem<'_> {
    type Owned = OwnedArdClipboardItem;

    fn into_owned(self) -> Self::Owned {
        OwnedArdClipboardItem {
            identifier: self.identifier.into_owned(),
            flavor_flags: self.flavor_flags,
            flavors: self.flavors.into_iter().map(IntoOwned::into_owned).collect(),
            flavor_data: self.flavor_data.into_owned(),
        }
    }
}

/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/006adf6faf5a07a81dd560376c58a8a8eb4111a1/include/freevnc/ard.h#L104-L109
#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdClipboardFlavor<'a> {
    pub tag_class: VncStr<'a>,
    pub tag_type: VncStr<'a>,
}

impl_pdu_borrowing!(ArdClipboardFlavor, OwnedArdClipboardFlavor);

impl StaticHint for ArdClipboardFlavor<'_> {
    const HINT: &'static dyn Hint = &ArdClipboardHint::Flavor;
}

impl FindLength for ArdClipboardFlavor<'_> {
    const FIXED_PART_SIZE: usize = 4 /* tag class length */ + 4 /* tag type length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let tag_class_length = cast_length!(src.read_u32(), "tag class length")?;
        check_size!(in: src, size: tag_class_length);
        let _tag_class = src.read_slice(tag_class_length);

        check_size!(in: src, size: 4);
        let tag_type_length: usize = cast_length!(src.read_u32(), "tag type length")?;

        let Some(tag_length) = tag_class_length.checked_add(tag_type_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "tag_length",
            });
        };
        let Some(frame_length) = Self::FIXED_PART_SIZE.checked_add(tag_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            });
        };
        Ok(Some(frame_length))
    }
}

impl<'a, 'de: 'a> Decode<'de> for ArdClipboardFlavor<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let tag_class_length = cast_length!(src.read_u32(), "tag class length")?;
        ensure_size!(in: src, size: tag_class_length);
        let tag_class = VncStr::from_slice(src.read_slice(tag_class_length));

        ensure_size!(in: src, size: 4);
        let tag_type_length: usize = cast_length!(src.read_u32(), "tag type length")?;
        ensure_size!(in: src, size: tag_type_length);
        let tag_type = VncStr::from_slice(src.read_slice(tag_type_length));

        Ok(Self { tag_class, tag_type })
    }
}

impl Encode for ArdClipboardFlavor<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32(cast_length!(self.tag_class.len(), "tag class length")?);
        dst.write_slice(self.tag_class.as_bytes());

        dst.write_u32(cast_length!(self.tag_type.len(), "tag type length")?);
        dst.write_slice(self.tag_type.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE
            .saturating_add(self.tag_class.len())
            .saturating_add(self.tag_type.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for ArdClipboardFlavor<'_> {
    type Owned = OwnedArdClipboardFlavor;

    fn into_owned(self) -> Self::Owned {
        OwnedArdClipboardFlavor {
            tag_class: self.tag_class.into_owned(),
            tag_type: self.tag_type.into_owned(),
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdServerClipboardResponse<'a> {
    pub promised: bool,
    pub session_id: u32,
    pub uncompressed_size: u32,
    pub compressed_data: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdServerClipboardResponse, OwnedArdServerClipboardResponse);

impl StaticHint for ArdServerClipboardResponse<'_> {
    const HINT: &'static dyn Hint = &ArdClipboardHint::ServerResponse;
}

impl TypeTag for ArdServerClipboardResponse<'_> {
    const MESSAGE_TYPE: u8 = 31;
}

impl BodyFindLength for ArdServerClipboardResponse<'_> {
    const BODY_FIXED_PART_SIZE: usize =  1 /* padding */ + 1 /* promised */ + 1 /* reserved */ + 4 /* session id */ + 4 /* uncompressed size */ + 4 /* compressed size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        Padding::<1>::read(&mut src);

        let _promised = src.read_u8();
        let _reserved1 = src.read_u8();
        let _session_id = src.read_u32();

        let _uncompressed_size = src.read_u32();
        let compressed_size: usize = cast_length!(src.read_u32(), "compressed size")?;
        let Some(body_length) = Self::BODY_FIXED_PART_SIZE.checked_add(compressed_size) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "body_length",
            });
        };
        Ok(Some(body_length))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for ArdServerClipboardResponse<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let promised = src.read_u8() != 0;
        let _reserved1 = src.read_u8();
        let session_id = src.read_u32();

        let uncompressed_size = src.read_u32();

        let compressed_size: usize = cast_length!(src.read_u32(), "compressed data size")?;
        ensure_size!(in: src, size: compressed_size);
        let compressed_data = VncSlice::from_slice(src.read_slice(compressed_size));

        Ok(Self {
            promised,
            session_id,
            uncompressed_size,
            compressed_data,
        })
    }
}

impl EncodeBody for ArdServerClipboardResponse<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u8(u8::from(self.promised));
        dst.write_u8(0); // reserved1
        dst.write_u32(self.session_id); // session_id

        dst.write_u32(self.uncompressed_size);
        dst.write_u32(cast_length!(self.compressed_data.len(), "compressed data size")?);

        dst.write_slice(self.compressed_data.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.compressed_data.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl IntoOwned for ArdServerClipboardResponse<'_> {
    type Owned = OwnedArdServerClipboardResponse;

    fn into_owned(self) -> Self::Owned {
        OwnedArdServerClipboardResponse {
            promised: self.promised,
            session_id: self.session_id,
            uncompressed_size: self.uncompressed_size,
            compressed_data: self.compressed_data.into_owned(),
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdRequestClipboard {
    pub promised: bool,
    pub session_id: u32,
}

impl_pdu_pod!(ArdRequestClipboard);

impl StaticHint for ArdRequestClipboard {
    const HINT: &'static dyn Hint = &ArdClipboardHint::RequestClipboard;
}

impl TypeTag for ArdRequestClipboard {
    const MESSAGE_TYPE: u8 = 11;
}

impl BodyFindLength for ArdRequestClipboard {
    const BODY_FIXED_PART_SIZE: usize =  1 /* promised */ + 2 /* reserved */ + 4 /* session id */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdRequestClipboard {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let promised = src.read_u8() != 0;
        let _reserved1 = src.read_u16();
        let session_id = src.read_u32();

        Ok(Self { promised, session_id })
    }
}

impl EncodeBody for ArdRequestClipboard {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(u8::from(self.promised));
        dst.write_u16(0); // reserved1
        dst.write_u32(self.session_id);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

#[derive(Debug, PartialEq, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum ArdAutoPasteboardMode {
    Sync,
    Manual,
}

impl TryFrom<u16> for ArdAutoPasteboardMode {
    type Error = Error;
    fn try_from(value: u16) -> Result<Self, Error> {
        match value {
            1 => Ok(ArdAutoPasteboardMode::Sync),
            2 => Ok(ArdAutoPasteboardMode::Manual),
            value => Err(Error::Other {
                context: ErrorContext::new("failed to convert u16 into ArdAutoPasteboardMode").with_reason(
                    VncString::from(format!("unexpected mode: {value}, only 1 or 2 is allowed")),
                ),
            }),
        }
    }
}

impl From<&ArdAutoPasteboardMode> for u16 {
    fn from(value: &ArdAutoPasteboardMode) -> Self {
        match value {
            ArdAutoPasteboardMode::Sync => 1,
            ArdAutoPasteboardMode::Manual => 2,
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdAutoPasteboard {
    pub mode: ArdAutoPasteboardMode,
    pub reserved1: u16,
    pub reserved2: u16,
}

impl_pdu_pod!(ArdAutoPasteboard);

impl StaticHint for ArdAutoPasteboard {
    const HINT: &'static dyn Hint = &ArdClipboardHint::AutoPasteboard;
}

impl TypeTag for ArdAutoPasteboard {
    const MESSAGE_TYPE: u8 = 21;
}

impl BodyFindLength for ArdAutoPasteboard {
    const BODY_FIXED_PART_SIZE: usize =  1 /* padding */ + 2 /* mode */ + 4 /* reserved */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdAutoPasteboard {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let mode = ArdAutoPasteboardMode::try_from(src.read_u16())?;
        let reserved1 = src.read_u16();
        let reserved2 = src.read_u16();

        Ok(Self {
            mode,
            reserved1,
            reserved2,
        })
    }
}

impl EncodeBody for ArdAutoPasteboard {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(u16::from(&self.mode));
        dst.write_u16(self.reserved1);
        dst.write_u16(self.reserved2);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}
