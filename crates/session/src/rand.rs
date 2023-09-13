use ironvnc_pdu::cursor::WriteCursor;
use rand_core::CryptoRngCore;

pub fn write_random_bytes<R: CryptoRngCore + ?Sized>(length: usize, rand: &mut R, dst: &mut WriteCursor<'_>) {
    rand.fill_bytes(&mut dst.remaining_mut()[0..length]);
    dst.advance(length);
}
