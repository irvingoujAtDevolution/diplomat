use anyhow::Context;
use ironvnc::session::client::GenericAuthIdentity;
use tokio::net::TcpStream;

#[instrument(skip(auth_identity))]
pub async fn start(host: String, port: u16, auth_identity: GenericAuthIdentity) -> anyhow::Result<()> {
    info!("Connecting to server...");

    let mut stream = TcpStream::connect((host, port))
        .await
        .context("Couldn't connect to host using TCP")?;
    let connector = ironvnc::session::client::ClientConnector::from_auth_identity(auth_identity);

    info!("TCP connection established");

    let result = ironvnc_session_async::connector::connect(&mut stream, connector)
        .await
        .context("VNC connection sequence failed")?;

    info!(%result.version, %result.security, "Connection sequence ended");

    info!("Start final (active) stage");

    anyhow::bail!("Final phase not yet implemented");

    // loop {
    //     // TODO: Send FramebufferUpdateRequest and receive FramebufferUpdate from server (with a sleep)
    // }
}
