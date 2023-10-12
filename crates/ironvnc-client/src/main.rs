use anyhow::Context as _;
use ironvnc::connector::client::GenericAuthIdentity;
use ironvnc_client::cli;
use ironvnc_client::session::Backend;
use ironvnc_softbuffer::Frontend;
use rand_core::OsRng;

#[macro_use]
extern crate tracing;

fn main() -> anyhow::Result<()> {
    let args = cli::Args::parse();
    setup_logger();

    debug!("Args: {args:?}");

    let frontend = Frontend::init().context("frontend initialization")?;
    let frontend_handle = frontend.handle();

    let backend = Backend::init(
        args.host,
        args.port,
        GenericAuthIdentity::new(args.username, args.password, Some(Box::<OsRng>::default())),
        args.encodings,
    );
    let backend_handle = backend.handle();

    trace!("Create async runtime");

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("couldn't build async runtime")?;

    trace!("Start VNC session");

    std::thread::scope(|s| {
        s.spawn(|| {
            rt.block_on(backend.start(frontend_handle));
            trace!("VNC session terminated");
        });

        frontend.run(backend_handle)
    })
}

fn setup_logger() {
    use std::panic;

    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_env("IRONVNC_LOG").unwrap_or(EnvFilter::new(
        "info,ironvnc_client=debug,ironvnc_session_async=debug,ironvnc_session=debug,ironvnc_connector=debug,ironard_mvs=debug,ironvnc_async=debug",
    ));

    fmt().with_env_filter(filter).compact().init();

    panic::set_hook(Box::new(move |panic_info| {
        error!(%panic_info);
    }));
}
