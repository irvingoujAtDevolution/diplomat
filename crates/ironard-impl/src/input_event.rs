use aes::cipher::{Array, InOutBuf, KeyInit as _};
use anyhow::{Context as _, anyhow};
use cts::{EcbCs2, Encrypt as _};
use ironard_pdu::{ArdEncryptedInputEvent, ArdKeyEvent, ArdPointerEvent};
use ironvnc_core::{Encode as _, FindLength as _, Secret, WriteCursor};
use ironvnc_input::Keysym;
use ironvnc_rfc6143_pdu::client::PointerEvent;
use ironvnc_session::SessionResult;
use time::{Duration, OffsetDateTime};

pub const AES128_KEY_LEN: usize = 128 / 8;

pub(crate) struct ArdInputEncryptor {
    pub session_key: Secret<[u8; AES128_KEY_LEN]>,
    pub last_event_time: Option<Duration>,
}

impl ArdInputEncryptor {
    pub(crate) fn new_pointer_event(&mut self, pointer: PointerEvent) -> SessionResult<ArdEncryptedInputEvent> {
        let current_time = Duration::seconds(OffsetDateTime::now_utc().unix_timestamp());
        let time_interval = self
            .last_event_time
            .map(|last_event_time| {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "`current_time` is always > `last_event_time`, so it can't underflow"
                )]
                (current_time - last_event_time).whole_microseconds().try_into()
            })
            .transpose()?
            .unwrap_or(0);

        let mut bytes = [0; ArdPointerEvent::FIXED_PART_SIZE];
        ArdPointerEvent { pointer, time_interval }.encode_cursor(&mut WriteCursor::new(&mut bytes[..]))?;

        self.last_event_time = Some(current_time);

        self.encrypt_bytes_in_place(&mut bytes[..])?;

        Ok(ArdEncryptedInputEvent { encrypted_data: bytes })
    }

    pub(crate) fn new_key_event(&mut self, is_down: bool, key: Keysym) -> SessionResult<ArdEncryptedInputEvent> {
        let current_time = Duration::seconds(OffsetDateTime::now_utc().unix_timestamp());
        let time_interval = self
            .last_event_time
            .map(|last_event_time| {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "`current_time` is always > `last_event_time`, so it can't underflow"
                )]
                (current_time - last_event_time).whole_microseconds().try_into()
            })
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
        use aes::Aes128;

        type Aes128EcbEnc = EcbCs2<Aes128>;
        let key = Array::try_from(self.session_key.as_ref().as_slice()).context("AES128 key length is not 16 bytes")?;
        let inout = InOutBuf::from(bytes);
        Aes128EcbEnc::new(&key)
            .encrypt_inout(inout)
            .map_err(|_| anyhow!("Aes128EcbEnc encryption failed: message is smaller than cipher's block size"))?;

        Ok(())
    }
}
