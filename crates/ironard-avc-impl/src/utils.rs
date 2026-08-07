use bytes::Bytes;

use crate::session::ArdAvcRand;

/// Extracts the SSRC from an RTP packet.
///
/// The SSRC is located at bytes 8-11 of the RTP header, as defined in [RFC 3550, Section 5.1].
///
/// [RFC 3550, Section 5.1]: https://datatracker.ietf.org/doc/html/rfc3550#section-5.1
pub(crate) fn extract_rtp_ssrc(bytes: &Bytes) -> Option<u32> {
    bytes
        .get(8..12)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_be_bytes)
}

/// Extracts the SSRC from a compound RTCP packet.
///
/// According to [RFC 3550, Section 6.1], the first packet in a compound RTCP packet
/// MUST always be either a Sender Report (SR) or a Receiver Report (RR).
/// The SSRC is the first field in both SR and RR packets and appears
/// immediately after the RTCP header (which is 4 bytes long).
///
/// Therefore, the SSRC is located at bytes 4-7 of the RTCP packet.
///
/// # Important Note:
///
/// According to [RFC 3550, Section 6.1], all RTCP packets MUST be sent in a compound packet
/// of at least two individual packets. Under this assumption, the SSRC can be reliably extracted
/// from the first RTCP packet, because it is guaranteed to be either SR or RR packet.
///
/// Later specifications relaxed requirements about RTCP packet format. For example, [RFC 5506] defines
/// reduced-size RTCP, which allows sending individual RTCP packets that do not start with SR or RR.
///
/// This does not appear to be the case for AVConference. It extracts the SSRC the same way as described above,
/// which suggests that it uses the classic RTCP packet format.
///
/// [RFC 3550, Section 6.1]: https://datatracker.ietf.org/doc/html/rfc3550#section-6.1
/// [RFC 5506]: https://datatracker.ietf.org/doc/html/rfc5506
pub(crate) fn extract_rtcp_ssrc(bytes: &Bytes) -> Option<u32> {
    bytes
        .get(4..8)
        .and_then(|ssrc_bytes| ssrc_bytes.try_into().ok())
        .map(u32::from_be_bytes)
}

/// Generates the local SSRCs for audio and video streams.
///
/// # Returns
///
/// `(audio_ssrc, video_ssrc)`
///
/// # Guarantees
///
/// - Both values are non-zero
/// - `video_ssrc` + `tiles_per_frame` does not overflow `u32::MAX`
/// - `audio_ssrc` is not within the `video_ssrc..video_ssrc + tiles_per_frame` range
pub(crate) fn generate_ssrcs(rand: &mut ArdAvcRand, tiles_per_frame: u8) -> (u32, u32) {
    let audio_ssrc = loop {
        let n = rand.0.next_u32();
        if n != 0 {
            break n;
        }
    };

    let tiles_per_frame = u32::from(tiles_per_frame);
    let video_ssrc = loop {
        let n = rand.0.next_u32();
        if n != 0 && n.checked_add(tiles_per_frame).is_some() && !(n..n + tiles_per_frame).contains(&audio_ssrc) {
            break n;
        }
    };

    (audio_ssrc, video_ssrc)
}
