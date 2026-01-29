use ironvnc_core::{
    Decode, Encode, Encoding, EncodingId, Error, ErrorContext, FindLength, Hint, IntoOwned, Padding, PixelFormat,
    ReadCursor, StaticHint, VncSlice, WriteCursor, cast_int, cast_length, ensure_fixed_part_size, ensure_size,
    impl_pdu_borrowing,
};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VmrcCacheUpdate<'a> {
    pub operation: CacheOperation<'a>,
    pub slot: i16,
}

impl FindLength for VmrcCacheUpdate<'_> {
    const FIXED_PART_SIZE: usize = 1 /* opcode */ + 2 /* slot */ + 2 /* length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);
        ensure_size!(in: src, size: 1);

        let code = OperationCode::try_from(src.read_i8())?;
        let length = match code {
            OperationCode::Init => CacheOperation::INIT_LENGTH,
            OperationCode::Begin | OperationCode::End | OperationCode::Replay => {
                ensure_size!(in: src, size: 4);
                let _ = src.read_i16();
                let length: usize = cast_length!(src.read_i16(), "length")?;
                length
            }
        };

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`length` max value is i16::MAX.\
        `Self::FIXED_PART_SIZE` + i16::MAX = 32_772, which can't overflow usize"
        )]
        Ok(Some(Self::FIXED_PART_SIZE + length))
    }
}

impl<'de> Decode<'de> for VmrcCacheUpdate<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let code = OperationCode::try_from(src.read_i8())?;
        let slot = src.read_i16();
        let length = src.read_i16();

        let opcode = CacheOperation::decode_cursor(src, code, length)?;

        Ok(VmrcCacheUpdate {
            operation: opcode,
            slot,
        })
    }
}

impl Encode for VmrcCacheUpdate<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_i8(self.operation.code().into());
        dst.write_i16(self.slot);

        self.operation.encode_cursor(dst)?;

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let length = match &self.operation {
            CacheOperation::Init { .. } => CacheOperation::INIT_LENGTH,
            CacheOperation::Begin { data } => data.len(),
            CacheOperation::End { data } => data.len(),
            CacheOperation::Replay { data } => data.len(),
        };

        let frame_length = Self::FIXED_PART_SIZE.saturating_add(length);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl_pdu_borrowing!(VmrcCacheUpdate, OwnedVmrcCacheUpdate);

impl Encoding for VmrcCacheUpdate<'_> {
    const ID: EncodingId = EncodingId::VMWARE_UPDATE_CACHE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;
    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }
    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        VmrcCacheUpdate::find_frame_length(bytes)
    }
}

impl IntoOwned for VmrcCacheUpdate<'_> {
    type Owned = OwnedVmrcCacheUpdate;

    fn into_owned(self) -> Self::Owned {
        OwnedVmrcCacheUpdate {
            operation: self.operation.into_owned(),
            slot: self.slot,
        }
    }
}

#[derive(Debug)]
pub struct VmrcCacheUpdateHint;

impl Hint for VmrcCacheUpdateHint {
    fn as_str(&self) -> &'static str {
        "VmrcCacheUpdate"
    }
}

impl StaticHint for VmrcCacheUpdate<'_> {
    const HINT: &'static dyn Hint = &VmrcCacheUpdateHint;
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum CacheOperation<'a> {
    Init { length: i16, cache_entries: i16 },
    Begin { data: VncSlice<'a> },
    End { data: VncSlice<'a> },
    Replay { data: VncSlice<'a> },
}

impl CacheOperation<'_> {
    const INIT_LENGTH: usize = 12 /* padding */ + 2 /* update cache entries */;

    fn code(&self) -> OperationCode {
        match self {
            CacheOperation::Init { .. } => OperationCode::Init,
            CacheOperation::Begin { .. } => OperationCode::Begin,
            CacheOperation::End { .. } => OperationCode::End,
            CacheOperation::Replay { .. } => OperationCode::Replay,
        }
    }
}

impl IntoOwned for CacheOperation<'_> {
    type Owned = CacheOperation<'static>;

    fn into_owned(self) -> Self::Owned {
        match self {
            CacheOperation::Init { length, cache_entries } => CacheOperation::Init { length, cache_entries },
            CacheOperation::Begin { data } => CacheOperation::Begin {
                data: data.into_owned(),
            },
            CacheOperation::End { data } => CacheOperation::End {
                data: data.into_owned(),
            },
            CacheOperation::Replay { data } => CacheOperation::Replay {
                data: data.into_owned(),
            },
        }
    }
}

impl<'de> CacheOperation<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>, code: OperationCode, length: i16) -> Result<Self, Error> {
        match code {
            OperationCode::Init => {
                ensure_size!(name: "Opcode", in: src, size: CacheOperation::INIT_LENGTH);

                Padding::<8>::read(src);
                let cache_entries = src.read_i16();
                Padding::<4>::read(src);

                Ok(CacheOperation::Init { length, cache_entries })
            }
            OperationCode::Begin => {
                let length: usize = cast_length!(length, "Opcode", "length")?;
                ensure_size!(name: "Opcode", in: src, size: length);

                let data = src.read_slice(length);

                Ok(CacheOperation::Begin {
                    data: VncSlice::from_slice(data),
                })
            }
            OperationCode::End => {
                let length: usize = cast_length!(length, "Opcode", "length")?;
                ensure_size!(name: "Opcode", in: src, size: length);

                let data = src.read_slice(length);

                Ok(CacheOperation::End {
                    data: VncSlice::from_slice(data),
                })
            }
            OperationCode::Replay => {
                let length: usize = cast_length!(length, "Opcode", "length")?;
                ensure_size!(name: "Opcode", in: src, size: length);

                let data = src.read_slice(length);

                Ok(CacheOperation::Replay {
                    data: VncSlice::from_slice(data),
                })
            }
        }
    }
}

impl CacheOperation<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match &self {
            CacheOperation::Init { length, cache_entries } => {
                dst.write_i16(*length);
                ensure_size!(name: "Opcode", in: dst, size: CacheOperation::INIT_LENGTH);
                Padding::<8>::write(dst);
                dst.write_i16(*cache_entries);
                Padding::<4>::write(dst);
            }
            CacheOperation::Begin { data } => {
                let length: i16 = cast_int!(data.len(), "Opcode", "length")?;
                dst.write_i16(length);
                ensure_size!(name: "Opcode", in: dst, size: data.len());
                dst.write_slice(data.as_bytes());
            }
            CacheOperation::End { data } => {
                let length: i16 = cast_int!(data.len(), "Opcode", "length")?;
                dst.write_i16(length);
                ensure_size!(name: "Opcode", in: dst, size: data.len());
                dst.write_slice(data.as_bytes());
            }
            CacheOperation::Replay { data } => {
                let length: i16 = cast_int!(data.len(), "Opcode", "length")?;
                dst.write_i16(length);
                ensure_size!(name: "Opcode", in: dst, size: data.len());
                dst.write_slice(data.as_bytes());
            }
        }

        Ok(())
    }
}

pub enum OperationCode {
    Init,
    Begin,
    End,
    Replay,
}

impl TryFrom<i8> for OperationCode {
    type Error = Error;

    fn try_from(value: i8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(OperationCode::Init),
            1 => Ok(OperationCode::Begin),
            2 => Ok(OperationCode::End),
            3 => Ok(OperationCode::Replay),
            value => Err(Error::Other {
                context: ErrorContext::new("failed to decode operation code")
                    .with_reason(format!("unknown operation code value: {value}")),
            }),
        }
    }
}

impl From<OperationCode> for i8 {
    fn from(value: OperationCode) -> Self {
        match value {
            OperationCode::Init => 0,
            OperationCode::Begin => 1,
            OperationCode::End => 2,
            OperationCode::Replay => 3,
        }
    }
}
