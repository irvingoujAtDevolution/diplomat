#![no_main]

use bytes::Bytes;
use ironvnc_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_pdu::initialisation::{ClientInit, ServerInit};
use ironvnc_pdu::PduDecode;
use libfuzzer_sys::fuzz_target;

fn decode<M>(mut src: Bytes)
where
    M: core::fmt::Debug + PduDecode + PartialEq,
{
    let frame_length_res = M::find_frame_length(&src);

    let src_len_before = src.len();
    let decoded_msg_res = M::decode(&mut src);
    let src_len_after = src.len();

    match (decoded_msg_res, frame_length_res) {
        (Ok(_), Ok(frame_length)) => {
            assert_eq!(
                src_len_before - src_len_after,
                frame_length,
                "Message name: {}",
                M::HINT.as_str()
            );
        }
        (Ok(_), Err(_)) => panic!(
            "was able to decode a {} message but not to find the frame length",
            M::HINT.as_str()
        ),
        _ => {}
    }
}

fuzz_target!(|data: &[u8]| {
    let payload = Bytes::copy_from_slice(data);

    decode::<ProtocolVersion>(payload.clone());
    decode::<SecurityListV37>(payload.clone());
    decode::<SecurityChoiceV37>(payload.clone());
    decode::<SecurityChoiceV33>(payload.clone());
    decode::<SecurityResultV38>(payload.clone());
    decode::<SecurityResultV33>(payload.clone());
    decode::<ClientInit>(payload.clone());
    decode::<ServerInit>(payload.clone());
});
