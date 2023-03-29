use bytes::Bytes;
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::padding::Padding;
use proptest::prelude::*;

//= https://www.rfc-editor.org/rfc/rfc6143.html#section-7
//= type=test
//# For maximum
//# compatibility, messages should be generated with padding set to zero,
//# but message recipients should not assume padding has any particular
//# value.

fn assert_generated_padding_is_zeroed<const N: usize>() {
    let mut dst = [0; N];
    let mut cursor = WriteCursor::new(&mut dst);
    Padding::<N>::write(&mut cursor);
    assert!(cursor.eof());
    assert_eq!(cursor.pos(), N);
    assert_eq!(cursor.inner(), &[0; N]);
}

#[test]
fn generate_with_zeros() {
    assert_generated_padding_is_zeroed::<0>();
    assert_generated_padding_is_zeroed::<1>();
    assert_generated_padding_is_zeroed::<2>();
    assert_generated_padding_is_zeroed::<3>();
    assert_generated_padding_is_zeroed::<4>();
}

fn assert_padding_is_ignored<const N: usize>(src: &[u8]) {
    if src.len() < N {
        // ignore
        return;
    }

    let mut cursor = ReadCursor::new(src);

    let before = cursor.len();
    Padding::<N>::read(&mut cursor);
    let after = cursor.len();

    assert_eq!(before - after, N);
    assert_eq!(cursor.pos(), N);
}

fn buffer() -> impl Strategy<Value = Bytes> {
    (proptest::collection::vec(any::<u8>(), 0..5)).prop_map(Bytes::from)
}

#[test]
fn ignore_padding() {
    proptest!(|(src in buffer())| {
        assert_padding_is_ignored::<0>(&src);
        assert_padding_is_ignored::<1>(&src);
        assert_padding_is_ignored::<2>(&src);
        assert_padding_is_ignored::<3>(&src);
        assert_padding_is_ignored::<4>(&src);
    });
}
