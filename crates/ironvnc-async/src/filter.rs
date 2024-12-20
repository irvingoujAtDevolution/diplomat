use std::collections::VecDeque;
use std::io;

use ironvnc_core::WriteBuf;
use ironvnc_session::SessionEvent;

/// Trait which describes the filter whose aim is to handle and respond to server
/// for a certain packets that starts with the `interest` byte.
pub trait StreamFilter {
    /// Handles the PDU.
    fn filter(&mut self, src: &[u8], out: &mut WriteBuf) -> io::Result<()>;

    /// Finds the length of the PDU with the `interest` byte.
    fn find_length(&self, bytes: &[u8]) -> io::Result<Option<usize>>;

    /// Returns events which were fired during the work of the filter.
    fn take_events(&mut self) -> VecDeque<SessionEvent>;

    /// Returns the `interest` byte.
    fn interest(&self) -> u8;
}
