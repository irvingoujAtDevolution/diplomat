use core::net::{Ipv4Addr, SocketAddr};

use anyhow::Context as _;
use ironard_avc_transport::{ArdAvcSession, ArdAvcSessionReadOutcome};
use ironvnc::core::Secret;
use tokio::net::UdpSocket;

// It's not necessary to make it bigger because MTU is 1500.
const UDP_BUFFER_SIZE: usize = 2048;

pub(crate) struct ArdAvcIoSession {
    socket: UdpSocket,
    session: ArdAvcSession,
    packet_buffer: [u8; UDP_BUFFER_SIZE],
}

impl ArdAvcIoSession {
    pub(crate) async fn new(
        port: u16,
        host: &str,
        send_master_key: Secret<[u8; 46]>,
        recv_master_key: Secret<[u8; 46]>,
    ) -> anyhow::Result<Self> {
        let local_addr: SocketAddr = (Ipv4Addr::UNSPECIFIED, port).into();
        let socket = UdpSocket::bind(local_addr)
            .await
            .with_context(|| format!("failed to bind a UDP socket on {port}"))?;

        socket
            .connect((host, port))
            .await
            .with_context(|| format!("failed to connect server on {host}:{port}"))?;

        // TODO: Support IPv6. Currently, only IPv4 is supported.
        let session =
            ArdAvcSession::new(false, send_master_key, recv_master_key).context("failed to create ARD AVC session")?;

        Ok(Self {
            socket,
            session,
            packet_buffer: [0; UDP_BUFFER_SIZE],
        })
    }

    pub(crate) async fn read_message(&mut self) -> anyhow::Result<ArdAvcSessionReadOutcome> {
        let read = self
            .socket
            .recv(&mut self.packet_buffer[..])
            .await
            .context("failed to read a message")?;

        self.session
            .decrypt_received_packet(&self.packet_buffer[..read])
            .context("failed to decrypt a received message")
    }

    pub(crate) async fn send_rtcp(&mut self, bytes: &[u8]) -> anyhow::Result<()> {
        let encrypted = self
            .session
            .encrypt_rtcp(bytes)
            .context("failed to encrypt an RTCP packet")?;
        self.socket
            .send(&encrypted)
            .await
            .context("failed to send an RTCP packet")?;
        Ok(())
    }
}
