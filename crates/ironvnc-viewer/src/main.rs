#[macro_use]
extern crate tracing;

use anyhow::Context as _;
use ironvnc::connector::GenericAuthIdentity;
use ironvnc_softbuffer::Frontend;
use ironvnc_viewer::chat::NativeChatFactory;
use ironvnc_viewer::cli;
use ironvnc_viewer::cli::{Args, FileTransferArgs};
use ironvnc_viewer::select_display::NativeDisplaySelectFactory;
use ironvnc_viewer::session::{FileTransferOptions, SessionOptions, VncSession};
use rand_core::OsRng;

fn main() -> anyhow::Result<()> {
    let args = cli::Args::parse();
    setup_logger();

    debug!("Args: {args:?}");

    // Make clippy warning silent on non-windows platforms.
    #[allow(unused_mut)]
    let mut frontend = Frontend::init().context("frontend initialization")?;

    let host = args.host.clone();
    let port = args.port;

    let username = args.username.clone();
    let password = args.password.clone();
    let wheel_speed_factor = args.wheel_speed_factor;

    let enable_clipboard = !args.disable_clipboard;

    let vnc_session = VncSession::init(
        host,
        port,
        GenericAuthIdentity::new(username, password, Some(Box::<OsRng>::default())),
        args_to_session_options(args)?,
        wheel_speed_factor,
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
    vnc_ui_event_handler: ironvnc_viewer::session::VncUiEventHandler,
) -> anyhow::Result<(ironvnc_clipboard::WinClipboardGuard, ironvnc_clipboard::CliprdrProxy)> {
    let (cliprdr_proxy_tx, cliprdr_proxy_rx) = ironvnc_clipboard::cliprdr_proxy_channel();

    let (clipboard_guard, cliprdr_backend_factory) = match frontend.raw_window_handle()? {
        ironvnc_softbuffer::RawWindowHandle::Win32(hwnd) => {
            let hwnd = windows::Win32::Foundation::HWND(hwnd.hwnd.into());
            // SAFETY: `hwnd` is a valid window handle and will be valid for the lifetime of the
            // clipboard backend.
            unsafe { ironvnc_clipboard::WinClipboard::init(hwnd, cliprdr_proxy_tx.clone())? }
        }
        _ => anyhow::bail!("BUG: Invalid window handle on windows"),
    };

    frontend.set_cliprdr_proxy_tx(cliprdr_proxy_tx);

    let cliprdr_proxy = ironvnc_clipboard::CliprdrProxy::new(
        cliprdr_backend_factory,
        cliprdr_proxy_rx,
        Box::new(vnc_ui_event_handler),
    );

    Ok((clipboard_guard, cliprdr_proxy))
}

fn setup_logger() {
    use std::panic;

    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_env("IRONVNC_LOG").unwrap_or(EnvFilter::new(
        "info,ironvnc_clipboard=debug,ironvnc_viewer=debug,ironvnc_session=debug,ironvnc_connector=debug,ironard_mvs=debug,ironvnc_async=debug",
    ));

    fmt().with_env_filter(filter).compact().init();

    panic::set_hook(Box::new(move |panic_info| {
        error!(%panic_info);
    }));
}

fn args_to_session_options(args: Args) -> anyhow::Result<SessionOptions> {
    if args.desktop_size.is_some_and(|desktop_size| desktop_size.width == 0) {
        anyhow::bail!("desktop width can't be zero");
    }

    if args.desktop_size.is_some_and(|desktop_size| desktop_size.height == 0) {
        anyhow::bail!("desktop height can't be zero");
    }

    let file_transfer_options = args.file_transfer.map(|file_transfer_args| match file_transfer_args {
        FileTransferArgs::Download {
            path: file_to_download,
            save_to,
            compression,
        } => FileTransferOptions::Download {
            path: file_to_download,
            save_to,
            compression,
        },
        FileTransferArgs::Upload { dst_path, compression } => FileTransferOptions::Upload { dst_path, compression },
        FileTransferArgs::List { path } => FileTransferOptions::List { path },
        FileTransferArgs::DeleteFile { path } => FileTransferOptions::DeleteFile { path },
        FileTransferArgs::CreateFolder { path } => FileTransferOptions::CreateFolder { path },
        FileTransferArgs::RenameItem { path, new_path } => FileTransferOptions::RenameItem { path, new_path },
    });

    Ok(SessionOptions {
        disable_cursor: args.disable_cursor,
        enabled_encodings: args.enabled_encodings.0,
        disable_clipboard: args.disable_clipboard,
        requested_desktop_size: args.desktop_size,
        ultra_virtual_display: args.ultra_virtual_display,
        file_transfer_options,
        resolution_quality: args.resolution_quality,
    })
}
