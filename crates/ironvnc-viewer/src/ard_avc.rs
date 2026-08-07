use core::net::{Ipv4Addr, SocketAddr};
use core::pin::Pin;
use std::io;

use anyhow::Context as _;
use ironard_avc_transport::ArdAvcSocket;
use tokio::net::UdpSocket;

pub(crate) struct TokioArdAvcSocket {
    socket: UdpSocket,
    local_addr: SocketAddr,
    remote_addr: SocketAddr,
}

impl TokioArdAvcSocket {
    pub(crate) async fn new(port: u16, host: &str) -> anyhow::Result<Self> {
        let local_addr = (Ipv4Addr::UNSPECIFIED, port).into();
        let socket = UdpSocket::bind(local_addr)
            .await
            .with_context(|| format!("failed to bind a UDP socket on {port}"))?;

        socket
            .connect((host, port))
            .await
            .with_context(|| format!("failed to connect server on {host}:{port}",))?;
        let remote_addr = socket.peer_addr().context("failed to get remote address")?;
        Ok(Self {
            socket,
            local_addr,
            remote_addr,
        })
    }

    #[expect(clippy::unused_self, reason = "IPv6 is not supported yet")]
    pub(crate) fn is_ipv6(&self) -> bool {
        // TODO: Support IPv6. Currently, only IPv4 is supported.
        false
    }
}

impl ArdAvcSocket for TokioArdAvcSocket {
    fn send<'a>(&'a self, buf: &'a [u8]) -> Pin<Box<dyn Future<Output = io::Result<usize>> + Send + 'a>> {
        Box::pin(self.socket.send(buf))
    }

    fn recv<'a>(&'a self, buf: &'a mut [u8]) -> Pin<Box<dyn Future<Output = io::Result<usize>> + Send + 'a>> {
        Box::pin(self.socket.recv(buf))
    }

    fn close(&mut self) -> Pin<Box<dyn Future<Output = io::Result<()>> + Send>> {
        Box::pin(core::future::ready(Ok(())))
    }

    fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    fn peer_addr(&self) -> SocketAddr {
        self.remote_addr
    }
}
