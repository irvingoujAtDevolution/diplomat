#[derive(Debug)]
pub struct ReadCursor<'a> {
    inner: &'a [u8],
    pos: usize,
}

impl<'a> ReadCursor<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { inner: bytes, pos: 0 }
    }

    pub fn len(&self) -> usize {
        self.inner.len() - self.pos
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn eof(&self) -> bool {
        self.is_empty()
    }

    #[track_caller]
    pub fn remaining(&self) -> &[u8] {
        let idx = core::cmp::min(self.pos, self.inner.len());
        &self.inner[idx..]
    }

    pub fn inner(&self) -> &[u8] {
        self.inner
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    #[track_caller]
    pub fn read_array<const N: usize>(&mut self) -> [u8; N] {
        let bytes = &self.inner[self.pos..self.pos + N];
        self.pos += N;
        bytes.try_into().expect("N-elements array")
    }

    #[track_caller]
    pub fn read_slice(&mut self, n: usize) -> &'a [u8] {
        let bytes = &self.inner[self.pos..self.pos + n];
        self.pos += n;
        bytes
    }

    #[track_caller]
    pub fn read_remaining(&mut self) -> &'a [u8] {
        self.read_slice(self.len())
    }

    #[track_caller]
    pub fn read_u8(&mut self) -> u8 {
        u8::from_be_bytes(self.read_array::<1>())
    }

    #[track_caller]
    pub fn read_u16(&mut self) -> u16 {
        u16::from_be_bytes(self.read_array::<2>())
    }

    #[track_caller]
    pub fn read_u16_le(&mut self) -> u16 {
        u16::from_le_bytes(self.read_array::<2>())
    }

    #[track_caller]
    pub fn read_u32(&mut self) -> u32 {
        u32::from_be_bytes(self.read_array::<4>())
    }

    #[track_caller]
    pub fn read_u32_le(&mut self) -> u32 {
        u32::from_le_bytes(self.read_array::<4>())
    }

    #[track_caller]
    pub fn read_u64(&mut self) -> u64 {
        u64::from_be_bytes(self.read_array::<8>())
    }

    fn pack_high_low_to_u64(high: u32, low: u32) -> u64 {
        u64::from(high) << u32::BITS | u64::from(low)
    }

    #[track_caller]
    pub fn read_u64_be_high_low(&mut self) -> u64 {
        let high = self.read_u32();
        let low = self.read_u32();

        Self::pack_high_low_to_u64(high, low)
    }

    #[track_caller]
    pub fn read_u64_be_low_high(&mut self) -> u64 {
        let low = self.read_u32();
        let high = self.read_u32();

        Self::pack_high_low_to_u64(high, low)
    }

    #[track_caller]
    pub fn read_u64_le_high_low(&mut self) -> u64 {
        let high = self.read_u32_le();
        let low = self.read_u32_le();

        Self::pack_high_low_to_u64(high, low)
    }

    #[track_caller]
    pub fn read_u64_le_low_high(&mut self) -> u64 {
        let low = self.read_u32_le();
        let high = self.read_u32_le();

        Self::pack_high_low_to_u64(high, low)
    }

    #[track_caller]
    pub fn read_i16(&mut self) -> i16 {
        i16::from_be_bytes(self.read_array::<2>())
    }

    #[track_caller]
    pub fn read_i32(&mut self) -> i32 {
        i32::from_be_bytes(self.read_array::<4>())
    }

    #[track_caller]
    pub fn read_f64(&mut self) -> f64 {
        f64::from_be_bytes(self.read_array::<8>())
    }

    #[track_caller]
    pub fn peek<const N: usize>(&mut self) -> [u8; N] {
        self.inner[self.pos..self.pos + N].try_into().expect("N-elements array")
    }

    #[track_caller]
    pub fn peek_slice(&mut self, n: usize) -> &'a [u8] {
        &self.inner[self.pos..self.pos + n]
    }

    #[track_caller]
    pub fn peek_u8(&mut self) -> u8 {
        u8::from_be_bytes(self.peek::<1>())
    }

    #[track_caller]
    pub fn peek_u16(&mut self) -> u16 {
        u16::from_be_bytes(self.peek::<2>())
    }

    #[track_caller]
    pub fn peek_u32(&mut self) -> u32 {
        u32::from_be_bytes(self.peek::<4>())
    }

    pub fn advance(&mut self, len: usize) {
        self.pos += len;
    }

    pub fn advanced(&'a self, len: usize) -> ReadCursor<'a> {
        ReadCursor {
            inner: self.inner,
            pos: self.pos + len,
        }
    }

    pub fn rewind(&mut self, len: usize) {
        self.pos -= len;
    }

    pub fn rewinded(&'a self, len: usize) -> ReadCursor<'a> {
        ReadCursor {
            inner: self.inner,
            pos: self.pos - len,
        }
    }
}

#[derive(Debug)]
pub struct WriteCursor<'a> {
    inner: &'a mut [u8],
    pos: usize,
}

impl<'a> WriteCursor<'a> {
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Self { inner: bytes, pos: 0 }
    }

    pub fn len(&self) -> usize {
        self.inner.len() - self.pos
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn eof(&self) -> bool {
        self.is_empty()
    }

    #[track_caller]
    pub fn remaining(&self) -> &[u8] {
        &self.inner[self.pos..]
    }

    #[track_caller]
    pub fn remaining_mut(&mut self) -> &mut [u8] {
        &mut self.inner[self.pos..]
    }

    pub fn inner(&self) -> &[u8] {
        self.inner
    }

    pub fn inner_mut(&mut self) -> &mut [u8] {
        self.inner
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    #[track_caller]
    pub fn write_array<const N: usize>(&mut self, array: &[u8; N]) {
        self.inner[self.pos..self.pos + N].copy_from_slice(array);
        self.pos += N;
    }

    #[track_caller]
    pub fn write_slice(&mut self, slice: &[u8]) {
        let n = slice.len();
        self.inner[self.pos..self.pos + n].copy_from_slice(slice);
        self.pos += n;
    }

    #[track_caller]
    pub fn write_u8(&mut self, value: u8) {
        self.write_array(&value.to_be_bytes())
    }

    #[track_caller]
    pub fn write_u16(&mut self, value: u16) {
        self.write_array(&value.to_be_bytes())
    }

    #[track_caller]
    pub fn write_u16_le(&mut self, value: u16) {
        self.write_array(&value.to_le_bytes())
    }

    #[track_caller]
    pub fn write_u32(&mut self, value: u32) {
        self.write_array(&value.to_be_bytes())
    }

    #[track_caller]
    pub fn write_u32_le(&mut self, value: u32) {
        self.write_array(&value.to_le_bytes())
    }

    #[track_caller]
    pub fn write_u64(&mut self, value: u64) {
        self.write_array(&value.to_be_bytes())
    }

    fn unpack_u64_to_high_low(value: u64) -> (u32, u32) {
        let mask = u64::from(u32::MAX);

        let size_high: u32 = ((value & (mask << u32::BITS)) >> u32::BITS) as u32;
        let size_low: u32 = (value & mask) as u32;

        (size_high, size_low)
    }

    #[track_caller]
    pub fn write_u64_be_low_high(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32(size_low);
        self.write_u32(size_high);
    }

    #[track_caller]
    pub fn write_u64_be_high_low(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32(size_high);
        self.write_u32(size_low);
    }

    #[track_caller]
    pub fn write_u64_le_low_high(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32_le(size_low);
        self.write_u32_le(size_high);
    }

    #[track_caller]
    pub fn write_u64_le_high_low(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32_le(size_high);
        self.write_u32_le(size_low);
    }

    #[track_caller]
    pub fn write_i16(&mut self, value: i16) {
        self.write_array(&value.to_be_bytes())
    }

    #[track_caller]
    pub fn write_i32(&mut self, value: i32) {
        self.write_array(&value.to_be_bytes())
    }

    #[track_caller]
    pub fn write_f64(&mut self, value: f64) {
        self.write_array(&value.to_be_bytes())
    }

    pub fn advance(&mut self, len: usize) {
        self.pos += len;
    }

    pub fn advanced(&'a mut self, len: usize) -> WriteCursor<'a> {
        WriteCursor {
            inner: self.inner,
            pos: self.pos + len,
        }
    }

    pub fn rewind(&mut self, len: usize) {
        self.pos -= len;
    }

    pub fn rewinded(&'a mut self, len: usize) -> WriteCursor<'a> {
        WriteCursor {
            inner: self.inner,
            pos: self.pos - len,
        }
    }
}
