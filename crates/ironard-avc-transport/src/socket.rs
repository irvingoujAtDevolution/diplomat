use core::any::Any;
use core::future::Future;
use core::net::SocketAddr;
use core::pin::Pin;
use std::io;

pub trait ArdAvcSocket: Send + Any {
    fn send<'a>(&'a self, buf: &'a [u8]) -> Pin<Box<dyn Future<Output = io::Result<usize>> + Send + 'a>>;
    fn recv<'a>(&'a self, buf: &'a mut [u8]) -> Pin<Box<dyn Future<Output = io::Result<usize>> + Send + 'a>>;
    fn close(&mut self) -> Pin<Box<dyn Future<Output = io::Result<()>> + Send>>;
    fn local_addr(&self) -> SocketAddr;
    fn peer_addr(&self) -> SocketAddr;
}
