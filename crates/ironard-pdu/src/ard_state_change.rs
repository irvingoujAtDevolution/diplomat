use core::fmt;

use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, Padding, ReadCursor, StaticHint, StaticName as _,
    TypeTag, VncSlice, WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size,
    impl_pdu_borrowing,
};

pub const ARD_MSG_SERVER_FILE_REQUEST_ID: u8 = 30;
pub const ARD_MSG_SERVER_FILE_COPY: u8 = 34;

#[derive(Debug)]
pub struct ArdStateChangeHint;

impl Hint for ArdStateChangeHint {
    fn as_str(&self) -> &'static str {
        "ArdStateChange"
    }
}

#[derive(PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdStateChangeEvent(pub u16);

impl ArdStateChangeEvent {
    pub const USER_CLOSED_CONNECTION: Self = Self(1);
    pub const SERVER_PASTEBOARD_UPDATED: Self = Self(2);
    pub const SERVER_PASTEBOARD_NEEDS_DATA: Self = Self(3);
    pub const KEEP_ALIVE_PACKET: Self = Self(4);
    pub const DISPLAYS_ARE_SLEEPING: Self = Self(5);
    pub const DISPLAYS_ARE_ACTIVE: Self = Self(6);
    pub const USER_PAUSED_CONNECTION: Self = Self(7);
    pub const USER_RESUMED_CONNECTION: Self = Self(8);
    pub const USER_ALLOWED_CONTROL: Self = Self(9);
    pub const USER_ONLY_ALLOWS_OBSERVE: Self = Self(10);
    pub const CURSOR_IS_HIDDEN: Self = Self(11);
    pub const CURSOR_IS_VISIBLE: Self = Self(12);
    pub const CURSOR_IS_BUSY: Self = Self(13);
    pub const CURSOR_IS_NOT_BUSY: Self = Self(14);
    pub const DEVICE_LOCKED: Self = Self(15);
    pub const DEVICE_UNLOCKED: Self = Self(16);
    pub const USER_SESSION: Self = Self(17);

    pub fn name(&self) -> Option<&str> {
        match *self {
            Self::USER_CLOSED_CONNECTION => Some("USER_CLOSED_CONNECTION"),
            Self::SERVER_PASTEBOARD_UPDATED => Some("SERVER_PASTEBOARD_UPDATED"),
            Self::SERVER_PASTEBOARD_NEEDS_DATA => Some("SERVER_PASTEBOARD_NEEDS_DATA"),
            Self::KEEP_ALIVE_PACKET => Some("KEEP_ALIVE_PACKET"),
            Self::DISPLAYS_ARE_SLEEPING => Some("DISPLAYS_ARE_SLEEPING"),
            Self::DISPLAYS_ARE_ACTIVE => Some("DISPLAYS_ARE_ACTIVE"),
            Self::USER_PAUSED_CONNECTION => Some("USER_PAUSED_CONNECTION"),
            Self::USER_RESUMED_CONNECTION => Some("USER_RESUMED_CONNECTION"),
            Self::USER_ALLOWED_CONTROL => Some("USER_ALLOWED_CONTROL"),
            Self::USER_ONLY_ALLOWS_OBSERVE => Some("USER_ONLY_ALLOWS_OBSERVE"),
            Self::CURSOR_IS_HIDDEN => Some("CURSOR_IS_HIDDEN"),
            Self::CURSOR_IS_VISIBLE => Some("CURSOR_IS_VISIBLE"),
            Self::CURSOR_IS_BUSY => Some("CURSOR_IS_BUSY"),
            Self::CURSOR_IS_NOT_BUSY => Some("CURSOR_IS_NOT_BUSY"),
            Self::DEVICE_LOCKED => Some("DEVICE_LOCKED"),
            Self::DEVICE_UNLOCKED => Some("DEVICE_UNLOCKED"),
            Self::USER_SESSION => Some("USER_SESSION"),
            _ => None,
        }
    }
}

impl fmt::Debug for ArdStateChangeEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        <Self as fmt::Display>::fmt(self, f)
    }
}

impl fmt::Display for ArdStateChangeEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(name) = self.name() {
            write!(f, "{name}")
        } else {
            write!(f, "UNKNOWN({:#02x})", self.0)
        }
    }
}

#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdStateChange<'a> {
    pub flags: u16,
    pub event_type: ArdStateChangeEvent,
    pub data: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdStateChange, OwnedArdStateChange);

impl StaticHint for ArdStateChange<'_> {
    const HINT: &'static dyn Hint = &ArdStateChangeHint;
}

impl TypeTag for ArdStateChange<'_> {
    const MESSAGE_TYPE: u8 = 20;
}

impl BodyFindLength for ArdStateChange<'_> {
    const BODY_FIXED_PART_SIZE: usize =  1 /* padding */ + 2 /* size */ + 2 /* flags */ + 2 /* type */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        Padding::<1>::read(&mut src);

        let size = src.read_u16();
        let Some(payload_size) = size.checked_sub(4) else {
            return Err(Error::InvalidMessage {
                name: ArdStateChange::NAME,
                field: "size",
                reason: "size is less than 4 bytes",
            });
        };

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`payload_size` is less or equal to u16::MAX that can't overflow usize"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + usize::from(payload_size)))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for ArdStateChange<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let size: usize = cast_length!(src.read_u16(), "size")?;
        if size < 4 {
            return Err(Error::InvalidMessage {
                name: ArdStateChange::NAME,
                field: "size",
                reason: "size is less than 4 bytes",
            });
        }

        let flags = src.read_u16();
        let message_type = ArdStateChangeEvent(src.read_u16());

        let data = if let Some(payload_size) = size.checked_sub(4) {
            ensure_size!(in: src, size: payload_size);
            VncSlice::from_slice(src.read_slice(payload_size))
        } else {
            VncSlice::default()
        };

        Ok(Self {
            flags,
            event_type: message_type,
            data,
        })
    }
}

impl EncodeBody for ArdStateChange<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        let Some(data_size) = self.data.len().checked_add(4) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "data_size",
            });
        };
        dst.write_u16(cast_length!(data_size, "data size")?);
        dst.write_u16(self.flags);
        dst.write_u16(self.event_type.0);
        dst.write_slice(self.data.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.data.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl IntoOwned for ArdStateChange<'_> {
    type Owned = OwnedArdStateChange;

    fn into_owned(self) -> Self::Owned {
        OwnedArdStateChange {
            flags: self.flags,
            event_type: self.event_type,
            data: self.data.into_owned(),
        }
    }
}
