//! This crate contains split implementation of a [`ReadCursor`] and [`WriteCursor`].

/// ReadCursor is a wrapper around `&mut [u8]` and its purpose is to:
///
/// * Provide convenient methods such as [read_u8][`ReadCursor::read_u8`], [read_u16][`ReadCursor::read_u16`], etc.
/// * Guarantee syscall-free, infallible read access to a continuous slice of memory.
/// * Keep track of the number of bytes read.
/// * Allow peeking into the buffer without moving the internal pointer.
/// * Be `no-std` and `no-alloc` friendly, which [`std::io::Cursor`] is not as of today.
#[derive(Debug)]
pub struct ReadCursor<'a> {
    inner: &'a [u8],
    pos: usize,
}

impl<'a> ReadCursor<'a> {
    /// Creates a new cursor wrapping the provided underlying in-memory buffer.
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { inner: bytes, pos: 0 }
    }

    /// Returns the size of the remaining bytes.
    pub fn len(&self) -> usize {
        debug_assert!(self.pos <= self.inner.len());
        self.inner.len().saturating_sub(self.pos)
    }

    /// Returns `true` if there are no bytes left.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns whether cursor reached `EOF`.
    ///
    /// Uses `is_empty` under the hood.
    pub fn eof(&self) -> bool {
        self.is_empty()
    }

    /// Returns the remaining bytes.
    #[track_caller]
    pub fn remaining(&self) -> &[u8] {
        let idx = core::cmp::min(self.pos, self.inner.len());
        &self.inner[idx..]
    }

    /// Gets a reference to the underlying buffer wrapped by this cursor.
    pub fn inner(&self) -> &[u8] {
        self.inner
    }

    /// Returns the current position in the wrapped buffer.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Reads specified amount of bytes from the underlying in-memory buffer.
    ///
    /// # Panics
    ///
    /// Panics on out-of-bounds access.
    ///
    /// Panics on unsuccessful conversion.
    #[track_caller]
    pub fn read_array<const N: usize>(&mut self) -> [u8; N] {
        let bytes = &self.inner[self.pos..][..N];
        self.pos = self.pos.saturating_add(N);
        debug_assert_ne!(self.pos, usize::MAX);
        bytes.try_into().expect("N-elements array")
    }

    /// Reads specified amount of bytes from the underlying in-memory buffer.
    ///
    /// # Panics
    ///
    /// Panics on out-of-bounds access.
    #[track_caller]
    pub fn read_slice(&mut self, n: usize) -> &'a [u8] {
        let bytes = &self.inner[self.pos..][..n];
        self.pos = self.pos.saturating_add(n);
        debug_assert_ne!(self.pos, usize::MAX);
        bytes
    }

    /// Reads the remaining of the underlying in-memory buffer.
    #[track_caller]
    pub fn read_remaining(&mut self) -> &'a [u8] {
        self.read_slice(self.len())
    }

    /// Reads 8-bits unsigned integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_u8(&mut self) -> u8 {
        u8::from_be_bytes(self.read_array::<1>())
    }

    /// Reads 16-bits BE-encoded unsigned integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_u16(&mut self) -> u16 {
        u16::from_be_bytes(self.read_array::<2>())
    }

    /// Reads 16-bits LE-encoded unsigned integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_u16_le(&mut self) -> u16 {
        u16::from_le_bytes(self.read_array::<2>())
    }

    /// Reads 32-bits BE-encoded unsigned integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_u32(&mut self) -> u32 {
        u32::from_be_bytes(self.read_array::<4>())
    }

    /// Reads 64-bits BE-encoded unsigned integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_u32_le(&mut self) -> u32 {
        u32::from_le_bytes(self.read_array::<4>())
    }

    /// Reads 64-bits BE-encoded unsigned integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_u64(&mut self) -> u64 {
        u64::from_be_bytes(self.read_array::<8>())
    }

    /// Packs two 32-bit unsigned integers into a single 64-bit unsigned integer.
    fn pack_high_low_to_u64(high: u32, low: u32) -> u64 {
        (u64::from(high) << u32::BITS) | u64::from(low)
    }

    /// Packs two 32-bit integers into a single 64-bit integer.
    #[expect(clippy::as_conversions, reason = "value truncation is intended")]
    fn pack_high_low_to_i64(high: i32, low: i32) -> i64 {
        (i64::from(high) << i32::BITS) | i64::from(low as u32)
    }

    /// Reads two 32-bit BE-encoded unsigned integers and packs them into one 64-bits unsigned integer.
    ///
    /// The integer read first is the `high` part, and the next one is the `low` part.
    #[track_caller]
    pub fn read_u64_be_high_low(&mut self) -> u64 {
        let high = self.read_u32();
        let low = self.read_u32();

        Self::pack_high_low_to_u64(high, low)
    }

    /// Reads two 32-bit BE-encoded unsigned integers and packs them into one 64-bits unsigned integer.
    ///
    /// The integer read first is the `low` part, and the next one is the `high` part.
    #[track_caller]
    pub fn read_u64_be_low_high(&mut self) -> u64 {
        let low = self.read_u32();
        let high = self.read_u32();

        Self::pack_high_low_to_u64(high, low)
    }

    /// Reads two 32-bit LE-encoded integers and packs them into one 64-bits integer.
    ///
    /// The integer read first is the `high` part, and the next one is the `low` part.
    #[track_caller]
    pub fn read_u64_le_high_low(&mut self) -> u64 {
        let high = self.read_u32_le();
        let low = self.read_u32_le();

        Self::pack_high_low_to_u64(high, low)
    }

    /// Reads two 32-bit LE-encoded integers and packs them into one 64-bits integer.
    ///
    /// The integer read first is the `low` part, and the next one is the `high` part.
    #[track_caller]
    pub fn read_u64_le_low_high(&mut self) -> u64 {
        let low = self.read_u32_le();
        let high = self.read_u32_le();

        Self::pack_high_low_to_u64(high, low)
    }

    /// Reads 8-bits BE-encoded integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_i8(&mut self) -> i8 {
        i8::from_be_bytes(self.read_array::<1>())
    }

    /// Reads 16-bits BE-encoded integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_i16(&mut self) -> i16 {
        i16::from_be_bytes(self.read_array::<2>())
    }

    /// Reads 32-bits BE-encoded integer from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_i32(&mut self) -> i32 {
        i32::from_be_bytes(self.read_array::<4>())
    }

    /// Reads two 32-bit BE-encoded integers and packs them into one 64-bits integer.
    ///
    /// The integer read first is the `low` part, and the next one is the `high` part.
    #[track_caller]
    pub fn read_i64_be_low_high(&mut self) -> i64 {
        let low = self.read_i32();
        let high = self.read_i32();

        Self::pack_high_low_to_i64(high, low)
    }

    /// Reads 64-bits BE-encoded float from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_f64(&mut self) -> f64 {
        f64::from_be_bytes(self.read_array::<8>())
    }

    /// Reads 32-bits BE-encoded float from the underlying in-memory buffer.
    #[track_caller]
    pub fn read_f32(&mut self) -> f32 {
        f32::from_be_bytes(self.read_array::<4>())
    }

    /// Gets `N` elements from the underlying in-memory buffer. Does not update the internal pointer.
    ///
    /// # Panics
    ///
    /// Panics on out-of-bounds access.
    ///
    /// Panics on unsuccessful conversion.
    #[track_caller]
    pub fn peek<const N: usize>(&mut self) -> [u8; N] {
        self.inner[self.pos..][..N].try_into().expect("N-elements array")
    }

    /// Gets `N` elements from the underlying in-memory buffer. Does not update the internal pointer.
    ///
    /// # Panics
    ///
    /// Panics on out-of-bounds access.
    #[track_caller]
    pub fn peek_slice(&mut self, n: usize) -> &'a [u8] {
        &self.inner[self.pos..][..n]
    }

    /// Gets 8-bits unsigned integer from the underlying in-memory buffer. Does not update the internal pointer.
    #[track_caller]
    pub fn peek_u8(&mut self) -> u8 {
        u8::from_be_bytes(self.peek::<1>())
    }

    /// Gets 16-bits BE-encoded unsigned integer from the underlying in-memory buffer. Does not update the internal pointer.
    #[track_caller]
    pub fn peek_u16(&mut self) -> u16 {
        u16::from_be_bytes(self.peek::<2>())
    }

    /// Gets 32-bits BE-encoded unsigned integer from the underlying in-memory buffer. Does not update the internal pointer.
    #[track_caller]
    pub fn peek_u32(&mut self) -> u32 {
        u32::from_be_bytes(self.peek::<4>())
    }

    /// Advances the pointer of the cursor on a given `len`.
    pub fn advance(&mut self, len: usize) {
        self.pos = self.pos.saturating_add(len);
        debug_assert_ne!(self.pos, usize::MAX);
    }

    /// Creates new [`ReadCursor`], advanced on a given `len` from `Self`.
    #[must_use]
    pub fn advanced(&'a self, len: usize) -> ReadCursor<'a> {
        let pos = self.pos.saturating_add(len);
        debug_assert_ne!(pos, usize::MAX);
        ReadCursor { inner: self.inner, pos }
    }

    /// Rewinds pointer of a cursor on a given `len`.
    pub fn rewind(&mut self, len: usize) {
        debug_assert!(self.pos >= len);
        self.pos = self.pos.saturating_sub(len);
    }

    /// Creates new [`ReadCursor`], rewound on a given `len` from `Self`.
    #[must_use]
    pub fn rewound(&'a self, len: usize) -> ReadCursor<'a> {
        debug_assert!(self.pos >= len);
        let pos = self.pos.saturating_sub(len);
        ReadCursor { inner: self.inner, pos }
    }
}

/// WriteCursor is a wrapper around `&mut [u8]` and its purpose is to:
///
/// * Provide convenient methods such as [write_u8][`WriteCursor::write_u8`], [write_u16][`WriteCursor::write_u16`], etc.
/// * Guarantee syscall-free, infallible write access to a continuous slice of memory.
/// * Keep track of the number of bytes written.
/// * Allow backtracking to override a value previously written or skipped.
/// * Be `no-std` and `no-alloc` friendly, which [`std::io::Cursor`] is not as of today.
#[derive(Debug)]
pub struct WriteCursor<'a> {
    inner: &'a mut [u8],
    pos: usize,
}

impl<'a> WriteCursor<'a> {
    /// Creates a new cursor wrapping the provided the underlying in-memory buffer.
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Self { inner: bytes, pos: 0 }
    }

    /// Returns the size of the remaining bytes.
    pub fn len(&self) -> usize {
        debug_assert!(self.pos <= self.inner.len());
        self.inner.len().saturating_sub(self.pos)
    }

    /// Returns `true` if there are no bytes left.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns whether cursor reached EOF.
    ///
    /// Uses `is_empty` under the hood.
    pub fn eof(&self) -> bool {
        self.is_empty()
    }

    /// Returns the remaining bytes.
    #[track_caller]
    pub fn remaining(&self) -> &[u8] {
        &self.inner[self.pos..]
    }

    /// Returns the remaining bytes as a mutable reference.
    #[track_caller]
    pub fn remaining_mut(&mut self) -> &mut [u8] {
        &mut self.inner[self.pos..]
    }

    /// Gets a reference to the underlying buffer wrapped by this cursor.
    pub fn inner(&self) -> &[u8] {
        self.inner
    }

    /// Gets a reference to the underlying buffer wrapped by this cursor as a mutable reference.
    pub fn inner_mut(&mut self) -> &mut [u8] {
        self.inner
    }

    /// Returns the current position in the wrapped buffer.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Writes a given array into the underlying in-memory buffer.
    ///
    /// # Panics
    ///
    /// Panics on out-of-bounds access.
    #[track_caller]
    pub fn write_array<const N: usize>(&mut self, array: &[u8; N]) {
        self.inner[self.pos..][..N].copy_from_slice(array);
        self.pos = self.pos.saturating_add(N);
        debug_assert_ne!(self.pos, usize::MAX);
    }

    /// Writes a given slice of bytes into the underlying in-memory buffer.
    ///
    /// # Panics
    ///
    /// Panics on out-of-bounds access.
    #[track_caller]
    pub fn write_slice(&mut self, slice: &[u8]) {
        let n = slice.len();
        self.inner[self.pos..][..n].copy_from_slice(slice);
        self.pos = self.pos.saturating_add(n);
        debug_assert_ne!(self.pos, usize::MAX);
    }

    /// Writes 8-bits unsigned integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_u8(&mut self, value: u8) {
        self.write_array(&value.to_be_bytes())
    }

    /// Writes 16-bits BE-encoded unsigned integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_u16(&mut self, value: u16) {
        self.write_array(&value.to_be_bytes())
    }

    /// Writes 16-bits LE-encoded unsigned integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_u16_le(&mut self, value: u16) {
        self.write_array(&value.to_le_bytes())
    }

    /// Writes 32-bits BE-encoded unsigned integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_u32(&mut self, value: u32) {
        self.write_array(&value.to_be_bytes())
    }

    /// Writes 32-bits LE-encoded unsigned integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_u32_le(&mut self, value: u32) {
        self.write_array(&value.to_le_bytes())
    }

    /// Writes 64-bits BE-encoded unsigned integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_u64(&mut self, value: u64) {
        self.write_array(&value.to_be_bytes())
    }

    /// Unpacks two 32-bit BE-encoded unsigned integers from a single 64-bit buffer.
    #[expect(clippy::as_conversions, reason = "value truncation is intended")]
    fn unpack_u64_to_high_low(value: u64) -> (u32, u32) {
        let mask = u64::from(u32::MAX);

        let size_high: u32 = ((value & (mask << u32::BITS)) >> u32::BITS) as u32;
        let size_low: u32 = (value & mask) as u32;

        (size_high, size_low)
    }

    /// Writes packed 64-bits integer as two 32-bits BE-encoded unsigned integer into the underlying in-memory buffer.
    ///
    /// The integer written first is the `low` part, and the next one is the `high` part.
    #[track_caller]
    pub fn write_u64_be_low_high(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32(size_low);
        self.write_u32(size_high);
    }

    /// Writes packed 64-bits integer as two 32-bits BE-encoded unsigned integer into the underlying in-memory buffer.
    ///
    /// The integer written first is the `high` part, and the next one is the `low` part.
    #[track_caller]
    pub fn write_u64_be_high_low(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32(size_high);
        self.write_u32(size_low);
    }

    /// Writes packed 64-bits integer as two 32-bits LE-encoded unsigned integer into the underlying in-memory buffer.
    ///
    /// The integer written first is the `low` part, and the next one is the `high` part.
    #[track_caller]
    pub fn write_u64_le_low_high(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32_le(size_low);
        self.write_u32_le(size_high);
    }

    /// Writes packed 64-bits integer as two 32-bits LE-encoded unsigned integer into the underlying in-memory buffer.
    ///
    /// The integer written first is the `high` part, and the next one is the `low` part.
    #[track_caller]
    pub fn write_u64_le_high_low(&mut self, value: u64) {
        let (size_high, size_low) = Self::unpack_u64_to_high_low(value);

        self.write_u32_le(size_high);
        self.write_u32_le(size_low);
    }

    /// Writes 8-bits BE-encoded integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_i8(&mut self, value: i8) {
        self.write_array(&value.to_be_bytes())
    }

    /// Writes 16-bits BE-encoded integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_i16(&mut self, value: i16) {
        self.write_array(&value.to_be_bytes())
    }

    /// Writes 32-bits BE-encoded integer into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_i32(&mut self, value: i32) {
        self.write_array(&value.to_be_bytes())
    }

    /// Unpacks two 32-bit BE-encoded integers from a single 64-bit buffer.
    #[expect(clippy::as_conversions, reason = "value truncation is intended")]
    fn unpack_i64_to_high_low(value: i64) -> (i32, i32) {
        let high = (value >> i32::BITS) as i32;
        let low = value as i32;
        (high, low)
    }

    /// Writes packed 64-bits integer as two 32-bits BE-encoded integer into the underlying in-memory buffer.
    ///
    /// The integer written first is the `low` part, and the next one is the `high` part.
    #[track_caller]
    pub fn write_i64_be_low_high(&mut self, value: i64) {
        let (size_high, size_low) = Self::unpack_i64_to_high_low(value);

        self.write_i32(size_low);
        self.write_i32(size_high);
    }

    /// Writes 64-bits BE-encoded float into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_f64(&mut self, value: f64) {
        self.write_array(&value.to_be_bytes())
    }

    /// Writes 32-bits BE-encoded float into the underlying in-memory buffer.
    #[track_caller]
    pub fn write_f32(&mut self, value: f32) {
        self.write_array(&value.to_be_bytes())
    }

    /// Advances the pointer of the cursor on a given `len`.`
    pub fn advance(&mut self, len: usize) {
        self.pos = self.pos.saturating_add(len);
        debug_assert_ne!(self.pos, usize::MAX);
    }

    /// Creates new [`ReadCursor`], advanced on a given `len` from `Self`.
    #[must_use]
    pub fn advanced(&'a mut self, len: usize) -> WriteCursor<'a> {
        let pos = self.pos.saturating_add(len);
        debug_assert_ne!(self.pos, usize::MAX);
        WriteCursor { inner: self.inner, pos }
    }

    /// Rewinds pointer of a cursor on a given `len`.
    pub fn rewind(&mut self, len: usize) {
        debug_assert!(len <= self.pos);
        self.pos = self.pos.saturating_sub(len);
    }

    /// Creates new [`ReadCursor`], rewound on a given `len` from `Self`.
    #[must_use]
    pub fn rewound(&'a mut self, len: usize) -> WriteCursor<'a> {
        debug_assert!(len <= self.pos);
        let pos = self.pos.saturating_sub(len);
        WriteCursor { inner: self.inner, pos }
    }
}
