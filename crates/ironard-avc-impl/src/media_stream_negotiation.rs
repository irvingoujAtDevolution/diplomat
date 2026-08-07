use anyhow::Context as _;
use ironard_avc_pdu::{CallInfoBlob, MediaBlob};
use ironvnc_compression::zlib::{CompressionConfig, CompressionLevel, Compressor};
use ironvnc_core::WriteBuf;
use ironvnc_session::SessionResult;
use serde::{Deserialize, Serialize, Serializer};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Debug)]
pub struct MediaStreamOffer {
    #[serde(rename = "avcMediaStreamOptionRemoteEndpointInfo", with = "serde_bytes")]
    pub remote_endpoint_info: Vec<u8>,
    #[serde(rename = "avcMediaStreamNegotiatorMode")]
    pub negotiation_mode: i32,
    #[serde(rename = "avcMediaStreamNegotiatorMediaBlob", with = "serde_bytes")]
    pub negotiator_media_blob: Vec<u8>,
    #[serde(rename = "avcMediaStreamOptionCallID", serialize_with = "serialize_uuid")]
    pub call_id: Uuid,
}

impl MediaStreamOffer {
    pub fn from_bytes(bytes: &[u8]) -> SessionResult<Self> {
        let offer = plist::from_bytes(bytes).context("failed to deserialization MediaStreamOffer")?;
        Ok(offer)
    }

    pub fn to_vec(&self) -> SessionResult<Vec<u8>> {
        #[expect(
            clippy::std_instead_of_core,
            reason = "`io` module as part of `core` is still in nightly
         (see https://github.com/rust-lang/rust/issues/154046), but clippy falsely complains about it"
        )]
        let mut buf = { std::io::Cursor::new(Vec::new()) };
        plist::to_writer_binary(&mut buf, &self).context("failed to serialization MediaStreamOffer")?;
        Ok(buf.into_inner())
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub(crate) struct MediaStream {
    #[serde(rename = "avcMediaStreamNegotiatorMediaBlob", with = "serde_bytes")]
    pub negotiator_media_blob: Vec<u8>,
    #[serde(rename = "avcMediaStreamOptionRemoteEndpointInfo", with = "serde_bytes")]
    pub remote_endpoint_info: Vec<u8>,
}

impl MediaStream {
    pub(crate) fn from_bytes(bytes: &[u8]) -> SessionResult<Self> {
        let media_stream = plist::from_bytes(bytes).context("failed to deserialize MediaStream")?;
        Ok(media_stream)
    }
}

fn serialize_uuid<S>(uuid: &Uuid, s: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    uuid::fmt::Hyphenated::from_uuid(*uuid)
        .to_string()
        .to_uppercase()
        .serialize(s)
}

pub fn make_audio_offer(call_id: Uuid, local_ssrc: u32, buffer: &mut WriteBuf) -> SessionResult<Vec<u8>> {
    let remote_endpoint_info = CallInfoBlob::predefined().encode_proto();

    let negotiator_media_blob = MediaBlob::predefined_audio(local_ssrc).encode_proto();

    let mut encoder = Compressor::new(
        CompressionConfig::default()
            .with_header()
            .with_level(CompressionLevel::Level9),
    );
    encoder
        .compress(&negotiator_media_blob, buffer)
        .context("failed to compressed negotiator audio media blob")?;

    MediaStreamOffer {
        remote_endpoint_info,
        negotiation_mode: 8,
        negotiator_media_blob: buffer.filled().to_vec(),
        call_id,
    }
    .to_vec()
}

pub fn make_video_offer(call_id: Uuid, local_ssrc: u32, buffer: &mut WriteBuf) -> SessionResult<Vec<u8>> {
    let remote_endpoint_info = CallInfoBlob::predefined().encode_proto();

    let negotiator_media_blob = MediaBlob::predefined_video(local_ssrc).encode_proto();

    let mut encoder = Compressor::new(
        CompressionConfig::default()
            .with_header()
            .with_level(CompressionLevel::Level9),
    );
    encoder
        .compress(&negotiator_media_blob, buffer)
        .context("failed to compressed negotiator video media blob")?;

    MediaStreamOffer {
        remote_endpoint_info,
        negotiation_mode: 7,
        negotiator_media_blob: buffer.filled().to_vec(),
        call_id,
    }
    .to_vec()
}

/// Creates and serializes a `MediaStream`.
///
/// This function is only available when the `internal` feature is enabled.
#[cfg(feature = "internal")]
pub fn media_stream(negotiator_media_blob: Vec<u8>) -> SessionResult<Vec<u8>> {
    let mut compressed_negotiator_media_blob = WriteBuf::new();
    let mut zlib_compressor = Compressor::new(
        CompressionConfig::default()
            .with_header()
            .with_level(CompressionLevel::Level9),
    );
    zlib_compressor
        .compress(&negotiator_media_blob, &mut compressed_negotiator_media_blob)
        .context("failed to compress the negotiator media blob")?;

    let media_stream = MediaStream {
        negotiator_media_blob: compressed_negotiator_media_blob.into_inner(),
        remote_endpoint_info: CallInfoBlob::predefined().encode_proto(),
    };

    let mut out = WriteBuf::new();
    plist::to_writer_binary(&mut out, &media_stream).context("failed to serialize MediaStream")?;

    Ok(out.into_inner())
}
