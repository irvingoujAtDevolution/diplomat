use anyhow::Context as _;
use ironvnc::session::client::GenericAuthIdentity;
use ironvnc_cli::{cli, session};
use ironvnc_session_async::rand::OsRand;
use tap::prelude::*;

#[macro_use]
extern crate tracing;

fn main() {
    let args = cli::Args::parse();
    setup_logger();

    debug!("Args: {args:?}");

    run(args).pipe(exit);
}

fn setup_logger() {
    use std::panic;

    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_default_env().unwrap_or(EnvFilter::new(
        "ironvnc_cli=debug,ironvnc_session_async=debug,ironvnc_session=debug,info,ironard_mvs=debug",
    ));

    fmt().with_env_filter(filter).compact().init();

    panic::set_hook(Box::new(move |panic_info| {
        error!(%panic_info);
    }));
}

fn run(args: cli::Args) -> anyhow::Result<()> {
    trace!("Start async runtime");

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("Couldn't build async runtime")?;

    trace!("Start VNC session");

    rt.block_on(session::start(
        args.host,
        args.port,
        GenericAuthIdentity::new(args.username, args.password, Some(Box::<OsRand>::default())),
        args.encodings.0,
        args.frames_dir,
    ))
    .tap(|res| match res {
        Ok(()) => {
            info!("VNC session terminated normally");
        }
        Err(e) => {
            error!("{e:#}");
        }
    })
}

fn exit(res: anyhow::Result<()>) -> ! {
    match res {
        Ok(()) => std::process::exit(0),
        Err(e) => {
            eprintln!("{e:?}");
            std::process::exit(1);
        }
    }
}
