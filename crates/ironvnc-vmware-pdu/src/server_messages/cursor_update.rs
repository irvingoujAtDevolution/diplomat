use ironvnc_core::{
    Encode, Encoding, EncodingId, Error, ErrorContext, GetHint, Hint, IntoOwned, Padding, PixelFormat, ReadCursor,
    StaticName, VncSlice, WriteCursor, check_size, ensure_fixed_part_size, ensure_size,
};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VmrcCursorUpdate<'a> {
    Classic { inner: VmrcClassicCursorUpdateType<'a> },
    Alpha { inner: VmrcAlphaCursorUpdateType<'a> },
}

impl<'a> VmrcCursorUpdate<'a> {
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `code` (read from input) is `VmrcCursorUpdateTypeCode::Classic` and
    ///   the `size * 2` cannot be represented as `usize`.
    /// * `raw_data` does not have enough data to read the [`VmrcCursorUpdate`].
    pub fn decode_cursor(raw_data: &'a [u8], size: usize) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: raw_data);
        let mut src = ReadCursor::new(raw_data);

        let code = VmrcCursorUpdateTypeCode::try_from(src.read_u8())?;
        Padding::<1>::read(&mut src);

        match code {
            VmrcCursorUpdateTypeCode::Classic => {
                let cursor_data_length = size.checked_mul(2).ok_or(Error::FieldTooBig {
                    name: Self::NAME,
                    field: "cursor_length",
                })?;
                ensure_size!(in: src, size: cursor_data_length);
                Ok(VmrcCursorUpdate::Classic {
                    inner: VmrcClassicCursorUpdateType::new(src.read_slice(size), src.read_slice(size))?,
                })
            }
            VmrcCursorUpdateTypeCode::Alpha => {
                ensure_size!(in: src, size: size);
                Ok(VmrcCursorUpdate::Alpha {
                    inner: VmrcAlphaCursorUpdateType::new(src.read_slice(size)),
                })
            }
        }
    }
}

impl IntoOwned for VmrcCursorUpdate<'_> {
    type Owned = VmrcCursorUpdate<'static>;

    fn into_owned(self) -> Self::Owned {
        match self {
            VmrcCursorUpdate::Classic { inner } => VmrcCursorUpdate::Classic {
                inner: inner.into_owned(),
            },
            VmrcCursorUpdate::Alpha { inner } => VmrcCursorUpdate::Alpha {
                inner: inner.into_owned(),
            },
        }
    }
}

impl VmrcCursorUpdate<'_> {
    const FIXED_PART_SIZE: usize = 1 /* opcode */ + 1 /* padding */;

    fn find_frame_length(
        bytes: &[u8],
        rect_width: u16,
        rect_height: u16,
        pixel_format: &PixelFormat,
    ) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: 1);
        let code = VmrcCursorUpdateTypeCode::try_from(bytes[0])?;

        let num_pixels = usize::from(rect_width)
            .checked_mul(usize::from(rect_height))
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "num_pixels",
            })?;

        let size = num_pixels
            .checked_mul(usize::from(pixel_format.bits_per_pixel.bytes_per_pixel()))
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "size",
            })?;

        let size = match code {
            VmrcCursorUpdateTypeCode::Classic => size.checked_mul(2).ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "size",
            })?,
            VmrcCursorUpdateTypeCode::Alpha => size,
        };

        let frame_length = Self::FIXED_PART_SIZE.checked_add(size).ok_or(Error::FieldTooBig {
            name: Self::NAME,
            field: "frame_length",
        })?;

        Ok(Some(frame_length))
    }
}

impl Encode for VmrcCursorUpdate<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        match self {
            VmrcCursorUpdate::Classic { inner } => {
                dst.write_u8(VmrcClassicCursorUpdateType::code().into());
                Padding::<1>::write(dst);
                inner.encode_cursor(dst)?;
            }
            VmrcCursorUpdate::Alpha { inner } => {
                dst.write_u8(VmrcAlphaCursorUpdateType::code().into());
                Padding::<1>::write(dst);
                inner.encode_cursor(dst)?;
            }
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let cursor_data_length = match self {
            VmrcCursorUpdate::Classic { inner } => inner.frame_length(),
            VmrcCursorUpdate::Alpha { inner } => inner.frame_length(),
        };

        let frame_length = Self::FIXED_PART_SIZE.saturating_add(cursor_data_length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl StaticName for VmrcCursorUpdate<'_> {
    const NAME: &'static str = "VmrcCursorUpdate";
}

impl Encoding for VmrcCursorUpdate<'_> {
    const ID: EncodingId = EncodingId::VMWARE_CURSOR;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;
    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(
        bytes: &[u8],
        pixel_format: &PixelFormat,
        rect_width: u16,
        rect_height: u16,
    ) -> Result<Option<usize>, Error> {
        VmrcCursorUpdate::find_frame_length(bytes, rect_width, rect_height, pixel_format)
    }
}

#[derive(Debug)]
pub enum VmrcCursorUpdateTypeHint {
    Classic,
    Alpha,
}

impl Hint for VmrcCursorUpdateTypeHint {
    fn as_str(&self) -> &'static str {
        match &self {
            VmrcCursorUpdateTypeHint::Classic => "ClassicVmrcCursorUpdate",
            VmrcCursorUpdateTypeHint::Alpha => "AlphaVmrcCursorUpdate",
        }
    }
}

impl GetHint for VmrcCursorUpdate<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            VmrcCursorUpdate::Classic { .. } => &VmrcCursorUpdateTypeHint::Classic,
            VmrcCursorUpdate::Alpha { .. } => &VmrcCursorUpdateTypeHint::Alpha,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VmrcClassicCursorUpdateType<'a> {
    and_mask: VncSlice<'a>,
    xor_mask: VncSlice<'a>,
}

impl<'a> VmrcClassicCursorUpdateType<'a> {
    /// # Errors
    ///
    /// Returns an error if the `and_mask.len()` is not equal to `xor_mask.len()`.
    pub fn new(and_mask: &'a [u8], xor_mask: &'a [u8]) -> Result<Self, Error> {
        let and_mask_len = and_mask.len();
        let xor_mask_len = xor_mask.len();
        if and_mask_len != xor_mask_len {
            return Err(Error::Other {
                context: ErrorContext::new("invalid VmrcCursorUpdateType").with_reason(format!(
                    "and mask len ({and_mask_len}), xor mask len({xor_mask_len}), while they must be identical",
                )),
            });
        }
        Ok(VmrcClassicCursorUpdateType {
            and_mask: VncSlice::from_slice(and_mask),
            xor_mask: VncSlice::from_slice(xor_mask),
        })
    }

    pub fn code() -> VmrcCursorUpdateTypeCode {
        VmrcCursorUpdateTypeCode::Classic
    }

    pub fn and_mask(&self) -> &[u8] {
        self.and_mask.as_bytes()
    }
}

impl Encode for VmrcClassicCursorUpdateType<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "VmrcClassicCursorUpdateType", in: dst, size: self.frame_length());

        dst.write_slice(self.and_mask.as_bytes());
        dst.write_slice(self.xor_mask.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = self.and_mask.len().saturating_mul(2);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for VmrcClassicCursorUpdateType<'_> {
    type Owned = VmrcClassicCursorUpdateType<'static>;

    fn into_owned(self) -> Self::Owned {
        Self::Owned {
            and_mask: self.and_mask.into_owned(),
            xor_mask: self.xor_mask.into_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VmrcAlphaCursorUpdateType<'a> {
    cursor_bytes: VncSlice<'a>,
}

impl<'a> VmrcAlphaCursorUpdateType<'a> {
    pub fn new(cursor_bytes: &'a [u8]) -> Self {
        VmrcAlphaCursorUpdateType {
            cursor_bytes: VncSlice::from_slice(cursor_bytes),
        }
    }

    pub fn code() -> VmrcCursorUpdateTypeCode {
        VmrcCursorUpdateTypeCode::Alpha
    }

    pub fn cursor_bytes(&self) -> &[u8] {
        self.cursor_bytes.as_bytes()
    }
}

impl Encode for VmrcAlphaCursorUpdateType<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(name: "VmrcAlphaCursorUpdateType", in: dst, size: self.frame_length());

        dst.write_slice(self.cursor_bytes.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        self.cursor_bytes.len()
    }
}

impl IntoOwned for VmrcAlphaCursorUpdateType<'_> {
    type Owned = VmrcAlphaCursorUpdateType<'static>;

    fn into_owned(self) -> Self::Owned {
        Self::Owned {
            cursor_bytes: self.cursor_bytes.into_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum VmrcCursorUpdateTypeCode {
    Classic,
    Alpha,
}

impl TryFrom<u8> for VmrcCursorUpdateTypeCode {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(VmrcCursorUpdateTypeCode::Classic),
            1 => Ok(VmrcCursorUpdateTypeCode::Alpha),
            value => Err(Error::Other {
                context: ErrorContext::new("failed to decode VmrcCursorType")
                    .with_reason(format!("unknown VmrcCursorType value: {value}")),
            }),
        }
    }
}

impl From<VmrcCursorUpdateTypeCode> for u8 {
    fn from(value: VmrcCursorUpdateTypeCode) -> Self {
        match value {
            VmrcCursorUpdateTypeCode::Classic => 0,
            VmrcCursorUpdateTypeCode::Alpha => 1,
        }
    }
}
