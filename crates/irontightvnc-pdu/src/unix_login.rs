use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, VncStr, WriteCursor,
    cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

#[derive(Debug)]
pub struct TightUnixLoginCredentialsHint;

impl Hint for TightUnixLoginCredentialsHint {
    fn as_str(&self) -> &'static str {
        "TightUnixLoginCredentials"
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightUnixLoginCredentials<'a> {
    pub username: VncStr<'a>,
    pub password: VncStr<'a>,
}

impl_pdu_borrowing!(TightUnixLoginCredentials, OwnedTightUnixLoginCredentials);

impl IntoOwned for TightUnixLoginCredentials<'_> {
    type Owned = OwnedTightUnixLoginCredentials;

    fn into_owned(self) -> Self::Owned {
        OwnedTightUnixLoginCredentials {
            username: self.username.into_owned(),
            password: self.password.into_owned(),
        }
    }
}

impl StaticHint for TightUnixLoginCredentials<'_> {
    const HINT: &'static dyn Hint = &TightUnixLoginCredentialsHint;
}

impl FindLength for TightUnixLoginCredentials<'_> {
    const FIXED_PART_SIZE: usize = 4 /* username length */ + 4 /* password length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let username_length: usize = cast_length!(src.read_u32(), "username length")?;
        let password_length: usize = cast_length!(src.read_u32(), "password length")?;

        let Some(credentials_length) = username_length.checked_add(password_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "credentials_length",
            });
        };
        let Some(frame_length) = Self::FIXED_PART_SIZE.checked_add(credentials_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            });
        };

        Ok(Some(frame_length))
    }
}

impl Encode for TightUnixLoginCredentials<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32(cast_length!(self.username.len(), "username length")?);
        dst.write_u32(cast_length!(self.password.len(), "password length")?);

        dst.write_slice(self.username.as_bytes());
        dst.write_slice(self.password.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = Self::FIXED_PART_SIZE
            .saturating_add(self.username.len())
            .saturating_add(self.password.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl<'a> Decode<'a> for TightUnixLoginCredentials<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let username_length: usize = cast_length!(src.read_u32(), "username length")?;
        let password_length: usize = cast_length!(src.read_u32(), "password length")?;

        let Some(credentials_length) = username_length.checked_add(password_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "credentials_length",
            });
        };
        ensure_size!(in: src, size: credentials_length);

        let username = src.read_slice(username_length);
        let password = src.read_slice(password_length);

        Ok(TightUnixLoginCredentials {
            username: VncStr::from_slice(username),
            password: VncStr::from_slice(password),
        })
    }
}
