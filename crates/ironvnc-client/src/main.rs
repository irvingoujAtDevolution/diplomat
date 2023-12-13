use anyhow::Context as _;
use ironvnc::connector::client::GenericAuthIdentity;
use ironvnc_client::cli;
use ironvnc_client::session::{SessionOptions, VncSession};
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

    let vnc_session = VncSession::init(
        args.host,
        args.port,
        GenericAuthIdentity::new(args.username, args.password, Some(Box::<OsRng>::default())),
        SessionOptions {
            disable_cursor: args.disable_cursor,
            enabled_encodings: args.enabled_encodings.0,
            ard_display_id: args.ard_display_id,
        },
        args.wheel_speed_factor,
    );
    let ui_event_handler = vnc_session.ui_event_handler();

    trace!("Create async runtime");

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("couldn't build async runtime")?;

    trace!("Start VNC session");

    std::thread::scope(|s| {
        s.spawn(|| {
            rt.block_on(vnc_session.start(frontend_handle));
            trace!("VNC session terminated");
        });

        frontend.run(ui_event_handler, !args.disable_cursor)
    })
}

fn setup_logger() {
    use std::panic;

    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_env("IRONVNC_LOG").unwrap_or(EnvFilter::new(
        "info,ironvnc_client=debug,ironvnc_session=debug,ironvnc_connector=debug,ironard_mvs=debug,ironvnc_async=debug",
    ));

    fmt().with_env_filter(filter).compact().init();

    panic::set_hook(Box::new(move |panic_info| {
        error!(%panic_info);
    }));
}
