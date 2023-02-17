use bytes::{Bytes, BytesMut};
use ironvnc_proto::padding::Padding;
use proptest::prelude::*;

//= https://www.rfc-editor.org/rfc/rfc6143.html#section-7
//= type=test
//# For maximum
//# compatibility, messages should be generated with padding set to zero,
//# but message recipients should not assume padding has any particular
//# value.

fn assert_generated_padding_is_zeroed<const N: usize>() {
    let mut dst = BytesMut::new();
    Padding::<N>::write(&mut dst);
    assert_eq!(dst.len(), N);
    assert_eq!(dst.as_ref(), &[0; N]);
}

#[test]
fn generate_with_zeros() {
    assert_generated_padding_is_zeroed::<0>();
    assert_generated_padding_is_zeroed::<1>();
    assert_generated_padding_is_zeroed::<2>();
    assert_generated_padding_is_zeroed::<3>();
    assert_generated_padding_is_zeroed::<4>();
}

fn assert_padding_is_ignored<const N: usize>(mut src: Bytes) {
    if src.len() < N {
        // ignore
        return;
    }

    let before = src.len();
    Padding::<N>::read(&mut src);
    let after = src.len();

    assert_eq!(before - after, N);
}

fn buffer() -> impl Strategy<Value = Bytes> {
    (proptest::collection::vec(any::<u8>(), 0..5)).prop_map(Bytes::from)
}

#[test]
fn ignore_padding() {
    proptest!(|(src in buffer())| {
        assert_padding_is_ignored::<0>(src.clone());
        assert_padding_is_ignored::<1>(src.clone());
        assert_padding_is_ignored::<2>(src.clone());
        assert_padding_is_ignored::<3>(src.clone());
        assert_padding_is_ignored::<4>(src);
    });
}
