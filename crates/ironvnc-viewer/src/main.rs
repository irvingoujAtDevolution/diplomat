#![allow(
    unused_crate_dependencies,
    reason = "false positives because there is both a library and a binary"
)]

use std::io::IsTerminal as _;
use std::{env, io};

use anyhow::Context as _;
use clap::Parser as _;
use ironvnc::connector::{GenericAuthIdentity, PreconnectionBlob};
use ironvnc_cfg::jpeg_quality_level_to_encoding_id;
use ironvnc_softbuffer::Frontend;
use ironvnc_viewer::chat::NativeChatFactory;
use ironvnc_viewer::cli::{Args, Coloring};
use ironvnc_viewer::file_transfer_ui::NativeFileTransferUiFactory;
use ironvnc_viewer::select_display::NativeDisplaySelectFactory;
use ironvnc_viewer::session::{Dump, SessionOptions, TunnelSettings, VncSession};
use rand::SeedableRng as _;
use rand::rngs::{ChaCha20Rng, SysRng};
use tracing::{debug, error, trace};

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    setup_logger(args.coloring);

    debug!("Args: {args:?}");

    let mut frontend = Frontend::init().context("frontend initialization")?;

    let host = args.host.clone();
    let port = args.port;

    let username = args.username.clone();
    let password = args.password.clone();

    let tunnel_settings = if let Some(vmid) = &args.vmid {
        Some(TunnelSettings::Vmrc { vmid: vmid.to_owned() })
    } else if args.force_ws_port.is_some() || args.force_firmware_v7.is_some() {
        Some(TunnelSettings::Idrac {
            force_ws_port: args.force_ws_port.unwrap_or(false),
            force_firmware_v7: args.force_firmware_v7.unwrap_or(false),
            request_shared_session: args.request_shared_session,
            sharing_approval_mode: args.sharing_approval_mode.0,
        })
    } else {
        None
    };

    let enable_clipboard = !args.disable_clipboard;

    let rand = ChaCha20Rng::try_from_rng(&mut SysRng).expect("failed to construct ChaCha20Rng");
    let vnc_session = VncSession::init(
        host,
        port,
        GenericAuthIdentity::new(username, password, Some(Box::new(rand))),
        args_to_session_options(args)?,
        tunnel_settings,
    );
    let ui_event_handler = vnc_session.ui_event_handler();

    #[cfg(windows)]
    let (_clipboard_guard, clipboard_proxy) = if enable_clipboard {
        let (clipboard_guard, clipboard_proxy) = init_clipboard_windows(&mut frontend, ui_event_handler.clone())?;
        (Some(clipboard_guard), Some(clipboard_proxy))
    } else {
        (None, None)
    };

    #[cfg(not(windows))]
    let clipboard_proxy: Option<ironvnc_clipboard::CliprdrProxy> = None;

    // IMPORTANT: Clipboard initialization logic expands frontend handle functionality (setting the
    // TX channel side for the clipboard proxy) therefore frontend handle should be obtained only
    // after the clipboard was initialized.
    let frontend_handle = frontend.handle();

    frontend.set_chat_factory(Box::new(NativeChatFactory::new(ui_event_handler.clone())));
    frontend.set_select_display_factory(Box::new(NativeDisplaySelectFactory::new(ui_event_handler.clone())));
    frontend.set_file_transfer_ui_factory(Box::new(NativeFileTransferUiFactory::new(ui_event_handler.clone())));

    trace!("Start VNC session");

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("couldn't build async runtime")?;

    trace!("Start VNC session");

    std::thread::scope(|s| {
        s.spawn(|| {
            if let Some(clipboard_proxy) = clipboard_proxy {
                // Spawn cliprdr proxy task, which will be alive for the lifetime of the VNC session.
                rt.spawn(clipboard_proxy.run());
            }

            rt.block_on(vnc_session.start(frontend_handle));
            trace!("VNC session terminated");
        });

        frontend.run(ui_event_handler, enable_clipboard)
    })
}

#[cfg(windows)]
fn init_clipboard_windows(
    frontend: &mut Frontend,
    vnc_ui_event_handler: ironvnc_viewer::vnc_ui_event_handler::VncUiEventHandler,
) -> anyhow::Result<(ironvnc_clipboard::WinClipboardGuard, ironvnc_clipboard::CliprdrProxy)> {
    let (cliprdr_proxy_tx, cliprdr_proxy_rx) = ironvnc_clipboard::cliprdr_proxy_channel();

    let (clipboard_guard, cliprdr_backend_factory) = ironvnc_clipboard::WinClipboard::init(cliprdr_proxy_tx.clone())?;

    frontend.set_cliprdr_proxy_tx(cliprdr_proxy_tx);

    let cliprdr_proxy = ironvnc_clipboard::CliprdrProxy::new(
        cliprdr_backend_factory,
        cliprdr_proxy_rx,
        Box::new(vnc_ui_event_handler),
    );

    Ok((clipboard_guard, cliprdr_proxy))
}

fn setup_logger(coloring: Coloring) {
    use std::panic;

    use tracing_subscriber::{EnvFilter, fmt};

    let filter = EnvFilter::try_from_env("IRONVNC_LOG").unwrap_or_else(|_| EnvFilter::new(
        "info,ironard_impl=debug,ironvnc_clipboard=debug,ironvnc_viewer=debug,ironvnc_session=debug,ironvnc_connector=debug,ironard_mvs=debug,ironvnc_async=debug",
    ));

    let ansi = guess_ansi(coloring);

    fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .with_ansi(ansi)
        .compact()
        .init();

    panic::set_hook(Box::new(move |panic_info| {
        error!(%panic_info);
    }));
}

fn guess_ansi(coloring: Coloring) -> bool {
    match coloring {
        Coloring::Never => false,
        Coloring::Always => true,
        Coloring::Auto => {
            if env::var("NO_COLOR").is_ok() {
                return false;
            }

            match env::var("FORCE_COLOR").as_deref() {
                Ok("0" | "false" | "no" | "off") => return false,
                Ok(_) => return true,
                Err(_) => {}
            }

            if io::stderr().is_terminal() {
                if let Ok("dumb") = env::var("TERM").as_deref() {
                    return false;
                }

                return true;
            }

            false
        }
    }
}

fn args_to_session_options(args: Args) -> anyhow::Result<SessionOptions> {
    if args.desktop_size.is_some_and(|desktop_size| desktop_size.width == 0) {
        anyhow::bail!("desktop width can't be zero");
    }

    if args.desktop_size.is_some_and(|desktop_size| desktop_size.height == 0) {
        anyhow::bail!("desktop height can't be zero");
    }

    let mut enabled_encodings = args.enabled_encodings.0;

    if let Some(level) = args.jpeg_quality {
        enabled_encodings.insert(jpeg_quality_level_to_encoding_id(level)?);
    }

    Ok(SessionOptions {
        enable_cursor: !args.disable_cursor,
        enabled_encodings,
        enable_clipboard: !args.disable_clipboard,
        enable_extended_clipboard: !args.disable_extended_clipboard,
        requested_desktop_size: args.desktop_size,
        ultra_virtual_display: args.ultra_virtual_display,
        quality_mode: args.ard_quality_mode,
        ard_session_selection: args.ard_session_target.map(ironvnc_cfg::ArdSessionSelection::new),
        resolution_quality: args.resolution_quality,
        source_pixel_format: args.pixel_format,
        preconnection_blob: args
            .preconnection_blob
            .map(|payload| PreconnectionBlob::new(args.preconnection_id, payload)),
        is_vmrc: args.vmid.is_some(),
        request_shared_session: args.request_shared_session,
        sharing_approval_mode: args.sharing_approval_mode.0,
        idrac_command: args.idrac_command,
        wheel_speed_factor: args.wheel_speed_factor,
        dump: Dump {
            record: args.record_traffic,
            replay: args.replay_traffic,
            manifest: args.record_manifest,
            checksum: args.record_checksum,
            record_dir: args.record_dir,
        },
        exit_after: args.exit_after_secs,
    })
}
