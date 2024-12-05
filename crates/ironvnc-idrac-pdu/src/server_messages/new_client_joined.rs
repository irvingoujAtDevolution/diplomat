use ironvnc_core::{ensure_fixed_part_size, Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor};

use crate::server_messages::{IDracString, IpAddress, UserName};
use crate::{IP_ADDR_LENGTH, USER_NAME_LENGTH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct NewClientJoined {
    pub client_id: u32,
    pub client_name: UserName,
    pub ip_address: IpAddress,
}

impl FindLength for NewClientJoined {
    const FIXED_PART_SIZE: usize = 4 /* client id */ + USER_NAME_LENGTH + IP_ADDR_LENGTH;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for NewClientJoined {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(self.client_id);
        dst.write_array(&self.client_name.0);
        dst.write_array(&self.ip_address.0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'a, 'de: 'a> Decode<'de> for NewClientJoined {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(NewClientJoined {
            client_id: src.read_u32(),
            client_name: IDracString(src.read_array()),
            ip_address: IDracString(src.read_array()),
        })
    }
}

impl StaticName for NewClientJoined {
    const NAME: &'static str = "NewClientJoined";
}
