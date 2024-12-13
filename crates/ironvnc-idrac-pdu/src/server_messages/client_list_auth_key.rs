use ironvnc_core::{
    cast_int, check_fixed_part_size, ensure_fixed_part_size, ensure_size, Decode, Encode, Error, FindLength,
    ReadCursor, StaticName, WriteCursor,
};

use crate::server_messages::{IDracString, IpAddress, UserName};
use crate::{IP_ADDR_LENGTH, USER_NAME_LENGTH};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ConnectedClient {
    pub client_id: u32,
    pub user_name: UserName,
    pub ip_address: IpAddress,
}

impl ConnectedClient {
    const FIXED_PART_SIZE: usize = 4 /* client id */ + USER_NAME_LENGTH;

    pub fn encode_cursor(&self, dst: &mut WriteCursor<'_>, end_of_message: bool) -> Result<(), Error> {
        // Server skips the last byte if it is the end of the message.
        //
        // Reference: https://github.com/Devolutions/freevnc/blob/dc5ad02189d9ff0b4259af8b6714dcab37bf0ce3/libfreevnc/drac.c#L1155
        let ip_addr_effective_len: usize = if end_of_message {
            IP_ADDR_LENGTH - 1
        } else {
            IP_ADDR_LENGTH
        };
        ensure_size!(in: dst, size: Self::FIXED_PART_SIZE + ip_addr_effective_len);

        dst.write_u32_le(self.client_id);
        dst.write_array(&self.user_name.0);
        dst.write_slice(&self.ip_address.0[..ip_addr_effective_len]);

        Ok(())
    }
}

impl ConnectedClient {
    pub fn decode_cursor(src: &mut ReadCursor<'_>, end_of_message: bool) -> Result<Self, Error> {
        // Server skips the last byte if it is the end of the message.
        //
        // Reference: https://github.com/Devolutions/freevnc/blob/dc5ad02189d9ff0b4259af8b6714dcab37bf0ce3/libfreevnc/drac.c#L1155
        let ip_addr_effective_len: usize = if end_of_message {
            IP_ADDR_LENGTH - 1
        } else {
            IP_ADDR_LENGTH
        };

        ensure_size!(in: src, size: Self::FIXED_PART_SIZE + ip_addr_effective_len);

        Ok(ConnectedClient {
            client_id: src.read_u32_le(),
            user_name: IDracString(src.read_array()),
            ip_address: {
                let mut ip_address = [0; IP_ADDR_LENGTH];
                ip_address[..ip_addr_effective_len].copy_from_slice(src.read_slice(ip_addr_effective_len));
                IDracString(ip_address)
            },
        })
    }
}

impl StaticName for ConnectedClient {
    const NAME: &'static str = "ConnectedClient";
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClientListAuthKey {
    pub auth_key: u32,
    pub key2: [u8; 32],
    pub client_id: u32,
    pub user_prev: u32,
    pub user_name: UserName,
    pub ip_address: IpAddress,
    pub connected_clients: Vec<ConnectedClient>,
}

impl FindLength for ClientListAuthKey {
    const FIXED_PART_SIZE: usize = 4 /* auth key */ + 32 /* key2 */ + 4 /* client id */ + 4 /* user prev */ + USER_NAME_LENGTH + 4 /* number of connected clients */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        src.advance(Self::FIXED_PART_SIZE - 4 /* number of connected clients */);

        let num_connected_clients: usize = cast_int!(src.read_u32_le(), "number of connected clients")?;

        // Server skips the last byte of the message, so we need to subtract 1 byte from the expected size.
        //
        // Reference: https://github.com/Devolutions/freevnc/blob/dc5ad02189d9ff0b4259af8b6714dcab37bf0ce3/libfreevnc/drac.c#L1105
        Ok(Some(
            Self::FIXED_PART_SIZE
                + IP_ADDR_LENGTH
                + num_connected_clients * (ConnectedClient::FIXED_PART_SIZE + IP_ADDR_LENGTH)
                - 1,
        ))
    }
}

impl Encode for ClientListAuthKey {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32_le(self.auth_key);
        dst.write_array(&self.key2);
        dst.write_u32_le(self.client_id);
        dst.write_u32_le(self.user_prev);
        dst.write_array(&self.user_name.0);
        dst.write_u32_le(cast_int!(self.connected_clients.len(), "number of connected clients")?);

        // Server skips the last byte if it is the end of the message.
        //
        // Reference: https://github.com/Devolutions/freevnc/blob/dc5ad02189d9ff0b4259af8b6714dcab37bf0ce3/libfreevnc/drac.c#L1105
        let ip_addr_effective_len = if self.connected_clients.is_empty() {
            IP_ADDR_LENGTH - 1
        } else {
            IP_ADDR_LENGTH
        };

        dst.write_slice(&self.ip_address.0[..ip_addr_effective_len]);

        let mut iter = self.connected_clients.iter().peekable();
        while let Some(connected_client) = iter.next() {
            connected_client.encode_cursor(dst, iter.peek().is_none())?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        // Server skips the last byte of the message, so we need to subtract 1 byte from the expected size.
        //
        // Reference: https://github.com/Devolutions/freevnc/blob/dc5ad02189d9ff0b4259af8b6714dcab37bf0ce3/libfreevnc/drac.c#L1105
        Self::FIXED_PART_SIZE
            + IP_ADDR_LENGTH
            + self.connected_clients.len() * (ConnectedClient::FIXED_PART_SIZE + IP_ADDR_LENGTH)
            - 1
    }
}

impl Decode<'_> for ClientListAuthKey {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let auth_key = src.read_u32_le();
        let key2 = src.read_array();
        let client_id = src.read_u32_le();
        let user_prev = src.read_u32_le();
        let user_name = src.read_array();
        let num_connected_clients = src.read_u32_le();

        // Server skips the last byte if it is the end of the message.
        //
        // Reference: https://github.com/Devolutions/freevnc/blob/dc5ad02189d9ff0b4259af8b6714dcab37bf0ce3/libfreevnc/drac.c#L1105
        let ip_addr_effective_len = if num_connected_clients == 0 {
            IP_ADDR_LENGTH - 1
        } else {
            IP_ADDR_LENGTH
        };

        ensure_size!(in: src, size: ip_addr_effective_len);
        let mut ip_address = [0; IP_ADDR_LENGTH];
        ip_address[..ip_addr_effective_len].copy_from_slice(src.read_slice(ip_addr_effective_len));

        if num_connected_clients != 0 {
            let num_connected_clients: usize = cast_int!(num_connected_clients, "number of connected clients")?;
            // Server skips the last byte of the message, so we need to subtract 1 byte from the expected size.
            //
            // Reference: https://github.com/Devolutions/freevnc/blob/dc5ad02189d9ff0b4259af8b6714dcab37bf0ce3/libfreevnc/drac.c#L1105
            ensure_size!(in: src, size: num_connected_clients * (ConnectedClient::FIXED_PART_SIZE + IP_ADDR_LENGTH) - 1);
        }

        let mut connected_clients =
            Vec::with_capacity(cast_int!(num_connected_clients, "number of connected clients")?);

        for i in 0..num_connected_clients {
            let end_of_message = (i + 1) == num_connected_clients;
            connected_clients.push(ConnectedClient::decode_cursor(src, end_of_message)?);
        }

        Ok(ClientListAuthKey {
            auth_key,
            key2,
            client_id,
            user_prev,
            user_name: IDracString(user_name),
            ip_address: IDracString(ip_address),
            connected_clients,
        })
    }
}

impl StaticName for ClientListAuthKey {
    const NAME: &'static str = "ClientListAuthKey";
}

#[cfg(feature = "arbitrary")]
impl arbitrary::Arbitrary<'_> for ClientListAuthKey {
    fn arbitrary(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<Self> {
        let connected_clients_num = u.arbitrary_len::<ConnectedClient>()?;

        let mut ip_address: IDracString<IP_ADDR_LENGTH> = u.arbitrary()?;
        if connected_clients_num == 0 {
            ip_address.0[IP_ADDR_LENGTH - 1] = 0;
        }

        let mut connected_clients = Vec::with_capacity(connected_clients_num);
        for i in 0..connected_clients_num {
            let mut connected_client: ConnectedClient = u.arbitrary()?;
            if i + 1 == connected_clients_num {
                connected_client.ip_address.0[IP_ADDR_LENGTH - 1] = 0;
            }

            connected_clients.push(connected_client);
        }

        Ok(ClientListAuthKey {
            auth_key: u.arbitrary()?,
            key2: u.arbitrary()?,
            client_id: u.arbitrary()?,
            user_prev: u.arbitrary()?,
            user_name: u.arbitrary()?,
            ip_address,
            connected_clients,
        })
    }
}
