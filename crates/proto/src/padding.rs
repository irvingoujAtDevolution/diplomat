use bytes::{Buf as _, BufMut as _, Bytes, BytesMut};

/// Use this when handling padding
pub struct Padding<const N: usize>();

impl<const N: usize> Padding<N> {
    //= https://www.rfc-editor.org/rfc/rfc6143.html#section-7
    //# For maximum
    //# compatibility, messages should be generated with padding set to zero,
    //# but message recipients should not assume padding has any particular
    //# value.

    pub fn write(buf: &mut BytesMut) {
        buf.put_bytes(0, N);
    }

    pub fn read(buf: &mut Bytes) {
        buf.advance(N);
    }
}
