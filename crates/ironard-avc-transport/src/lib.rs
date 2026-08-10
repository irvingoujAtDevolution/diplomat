extern crate alloc;

use anyhow::{Context as _, bail};
use bytes::Bytes;
use ironvnc_core::Secret;
use rtc_srtp::context::Context;
use rtc_srtp::protection_profile::ProtectionProfile;
use time::OffsetDateTime;

cfg_select! {
    feature = "internal" => {
        pub const MASTER_KEY_LENGTH: usize = 32;
        pub const MASTER_SALT_LENGTH: usize = 14;
    }
    _ => {
        const MASTER_KEY_LENGTH: usize = 32;
        const MASTER_SALT_LENGTH: usize = 14;
    }
}

const UDP_IPV4_HEADER_SIZE: usize = 28;
const UDP_IPV6_HEADER_SIZE: usize = 48;

/// SRTP/SRTCP encryption and decryption context for an ARD AVC session.
///
/// This type is IO-free: the caller is responsible for sending and receiving
/// raw UDP packets:
/// * use [`decrypt_received_packet`](Self::decrypt_received_packet) to decrypt incoming packets
/// * use [`encrypt_rtcp`](Self::encrypt_rtcp) to encrypt outgoing RTCP packets.
pub struct ArdAvcSession {
    recv_crypto_ctx: Context,
    send_crypto_ctx: Context,
    is_ipv6: bool,
}

impl ArdAvcSession {
    pub fn new(
        is_ipv6: bool,
        send_master_key: Secret<[u8; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]>,
        recv_master_key: Secret<[u8; MASTER_KEY_LENGTH + MASTER_SALT_LENGTH]>,
    ) -> anyhow::Result<Self> {
        let recv_crypto_ctx = Context::new(
            &recv_master_key.as_ref()[..MASTER_KEY_LENGTH],
            &recv_master_key.as_ref()[MASTER_KEY_LENGTH..],
            ProtectionProfile::Aes256CmHmacSha1_80,
            None,
            None,
        )
        .context("failed to create recv crypto context")?;

        let send_crypto_ctx = Context::new(
            &send_master_key.as_ref()[..MASTER_KEY_LENGTH],
            &send_master_key.as_ref()[MASTER_KEY_LENGTH..],
            ProtectionProfile::Aes256CmHmacSha1_80,
            None,
            None,
        )
        .context("failed to create send crypto context")?;

        Ok(Self {
            recv_crypto_ctx,
            send_crypto_ctx,
            is_ipv6,
        })
    }

    /// Decrypts a raw SRTP/SRTCP packet received from the network.
    pub fn decrypt_received_packet(&mut self, raw: &[u8]) -> anyhow::Result<ArdAvcSessionReadOutcome> {
        // TODO: Do injecting of timestamp instead of using `OffsetDateTime::now_utc()` to get the arrival time of the packet.
        let time_now = OffsetDateTime::now_utc();
        let (bytes, is_rtp) = match detect_protocol(raw) {
            Some(Protocol::Rtcp) => {
                let decrypted = self
                    .recv_crypto_ctx
                    .decrypt_rtcp(raw)
                    .context("failed to decrypt RTCP message")?
                    .freeze();
                (decrypted, false)
            }
            Some(Protocol::Rtp) => {
                let decrypted = self
                    .recv_crypto_ctx
                    .decrypt_rtp(raw)
                    .context("failed to decrypt RTP message")?
                    .freeze();
                (decrypted, true)
            }
            None => {
                bail!("unexpected message");
            }
        };

        let network_packet_size = bytes.len()
            + if self.is_ipv6 {
                UDP_IPV6_HEADER_SIZE
            } else {
                UDP_IPV4_HEADER_SIZE
            }
            // The tag is removed by `decrypt_rtp`/`decrypt_rtcp`, but we still need to
            // account for its size in the network packet size. We add the RTP auth tag
            // length, as `network_packet_size` is used only for RTP. Accuracy for RTCP
            // is not required.
            + ProtectionProfile::Aes256CmHmacSha1_80.rtp_auth_tag_len();

        Ok(ArdAvcSessionReadOutcome {
            bytes,
            network_packet_size,
            is_rtp,
            arrival_time: time_now,
        })
    }

    /// Encrypts an RTCP packet for sending over the network.
    pub fn encrypt_rtcp(&mut self, bytes: &[u8]) -> anyhow::Result<Vec<u8>> {
        let encrypted = self
            .send_crypto_ctx
            .encrypt_rtcp(bytes)
            .context("failed to encrypt an RTCP packet")?;
        Ok(encrypted.to_vec())
    }
}

pub struct ArdAvcSessionReadOutcome {
    pub bytes: Bytes,
    pub network_packet_size: usize,
    pub is_rtp: bool,
    pub arrival_time: OffsetDateTime,
}

#[derive(Debug, PartialEq)]
enum Protocol {
    Rtp,
    Rtcp,
}

fn detect_protocol(bytes: &[u8]) -> Option<Protocol> {
    if bytes.len() < 2 {
        return None;
    }

    let version = bytes[0] >> 6;
    if version != 2 {
        // The version used by RTP and RTCP.
        return None;
    }

    // The detection logic is taken from AVConferenced.
    // `bytes[1]` corresponds to the packet type in RTCP. AVConferenced matches 192 and 193 as RTCP, although
    // these are not publicly known RTCP messages.
    // Apparently, this logic doesn't take into account the RTCP 207 packet type(ExtendedReport) from RFC 3611.
    if matches!(bytes[1], 192 | 193 | 200..=206) {
        Some(Protocol::Rtcp)
    } else {
        Some(Protocol::Rtp)
    }
}
