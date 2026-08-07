use core::cell::RefCell;
use core::net::{IpAddr, Ipv4Addr, SocketAddr};
use core::pin::Pin;
use std::collections::VecDeque;

use bytes::{BufMut as _, Bytes};
use ironard_avc_transport::ArdAvcSocket;

#[derive(Default)]
pub struct MockArdAvcSocket {
    // Interior mutability is needed because `recv` takes `&self` per the `ArdAvcSocket` trait signature.
    pub recv_queue: RefCell<VecDeque<Bytes>>,
    pub sent_packets: RefCell<Vec<Bytes>>,
}

impl MockArdAvcSocket {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn with_recv(self, packet: &[u8]) -> Self {
        assert!(!packet.is_empty(), "packet must not be empty");

        self.recv_queue.borrow_mut().push_back(Bytes::copy_from_slice(packet));
        self
    }
}

impl ArdAvcSocket for MockArdAvcSocket {
    fn send<'a>(&'a self, buf: &'a [u8]) -> Pin<Box<dyn Future<Output = std::io::Result<usize>> + Send + 'a>> {
        self.sent_packets.borrow_mut().push(Bytes::copy_from_slice(buf));
        Box::pin(core::future::ready(Ok(buf.len())))
    }

    fn recv<'a>(&'a self, mut buf: &'a mut [u8]) -> Pin<Box<dyn Future<Output = std::io::Result<usize>> + Send + 'a>> {
        let mut received_bytes = 0;

        if !self.recv_queue.borrow().is_empty() {
            let packet = self.recv_queue.borrow_mut().pop_front().expect("not empty");
            assert!(
                packet.len() <= buf.len(),
                "MockArdAvcSocket::recv buffer too small: packet length {} > buffer length {}",
                packet.len(),
                buf.len()
            );
            buf.put_slice(&packet);
            received_bytes = packet.len()
        }

        Box::pin(core::future::ready(Ok(received_bytes)))
    }

    fn close(&mut self) -> Pin<Box<dyn Future<Output = std::io::Result<()>> + Send>> {
        Box::pin(core::future::ready(Ok(())))
    }

    fn local_addr(&self) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 0)
    }

    fn peer_addr(&self) -> SocketAddr {
        SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 0)
    }
}
