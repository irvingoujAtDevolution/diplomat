use core::time::Duration;

use ironard_pdu::{ArdEncryptedInputEvent, ArdKeyEvent, ArdPointerEvent};
use ironvnc_core::{Encode, FindLength, Secret, WriteCursor};
use ironvnc_input::Keysym;
use ironvnc_rfc6143_pdu::client::PointerEvent;
use ironvnc_session::SessionResult;

pub const AES128_KEY_LEN: usize = 128 / 8;
pub type UnixTimeNowFn = fn() -> Duration;

pub(crate) struct ArdInputEncryptor {
    pub session_key: Secret<[u8; AES128_KEY_LEN]>,
    pub last_event_time: Option<Duration>,
    pub unix_time_now_callback: UnixTimeNowFn,
}

impl ArdInputEncryptor {
    pub fn new_pointer_event(&mut self, pointer: PointerEvent) -> SessionResult<ArdEncryptedInputEvent> {
        let current_time = (self.unix_time_now_callback)();
        let time_interval = self
            .last_event_time
            .map(|last_event_time| (current_time - last_event_time).as_micros().try_into())
            .transpose()?
            .unwrap_or(0);

        let mut bytes = [0; ArdPointerEvent::FIXED_PART_SIZE];
        ArdPointerEvent { pointer, time_interval }.encode_cursor(&mut WriteCursor::new(&mut bytes[..]))?;

        self.last_event_time = Some(current_time);

        self.encrypt_bytes_in_place(&mut bytes[..])?;

        Ok(ArdEncryptedInputEvent { encrypted_data: bytes })
    }

    pub fn new_key_event(&mut self, is_down: bool, key: Keysym) -> SessionResult<ArdEncryptedInputEvent> {
        let current_time = (self.unix_time_now_callback)();
        let time_interval = self
            .last_event_time
            .map(|last_event_time| (current_time - last_event_time).as_micros().try_into())
            .transpose()?
            .unwrap_or(0);

        let mut bytes = [0; ArdKeyEvent::FIXED_PART_SIZE];

        ArdKeyEvent {
            is_down,
            key: key.raw(),
            // QUESTION: It works properly with if pass 0. Do we need to do something extra about it?
            apple_key: 0,
            time_interval,
        }
        .encode_cursor(&mut WriteCursor::new(&mut bytes[..]))?;

        self.last_event_time = Some(current_time);

        self.encrypt_bytes_in_place(&mut bytes[..])?;

        Ok(ArdEncryptedInputEvent { encrypted_data: bytes })
    }

    fn encrypt_bytes_in_place(&self, bytes: &mut [u8]) -> SessionResult<()> {
        use aes::cipher::block_padding::NoPadding;
        use aes::cipher::{BlockEncryptMut, KeyInit};
        use aes::Aes128;
        use ecb::Encryptor as EcbEncryptor;

        let len = bytes.len();
        let _ = EcbEncryptor::<Aes128>::new(self.session_key.as_ref()[..].into())
            .encrypt_padded_mut::<NoPadding>(bytes, len)
            .map_err(|_| anyhow::anyhow!("AES128 padding error"))?;

        Ok(())
    }
}
