#[macro_use]
extern crate tracing;

use anyhow::Context as _;
use ironvnc::connector::GenericAuthIdentity;
use ironvnc::core::{BitsPerPixel, PixelFormat};
use ironvnc_cfg::{ColorOrder, PixelFormatArg};
use ironvnc_softbuffer::Frontend;
use ironvnc_viewer::chat::NativeChatFactory;
use ironvnc_viewer::cli::Args;
use ironvnc_viewer::file_transfer_ui::NativeFileTransferUiFactory;
use ironvnc_viewer::select_display::NativeDisplaySelectFactory;
use ironvnc_viewer::session::{SessionOptions, TunnelSettings, VncSession};
use rand_chacha::ChaCha20Rng;
use rand_chacha::rand_core::SeedableRng;

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    setup_logger();

    debug!("Args: {args:?}");

    // Make clippy warning silent on non-windows platforms.
    #[allow(unused_mut)]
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

    let rand = ChaCha20Rng::from_os_rng();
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

fn setup_logger() {
    use std::panic;

    use tracing_subscriber::{EnvFilter, fmt};

    let filter = EnvFilter::try_from_env("IRONVNC_LOG").unwrap_or(EnvFilter::new(
        "info,ironvnc_clipboard=debug,ironvnc_viewer=debug,ironvnc_session=debug,ironvnc_connector=debug,ironard_mvs=debug,ironvnc_async=debug",
    ));

    fmt().with_env_filter(filter).compact().init();

    panic::set_hook(Box::new(move |panic_info| {
        error!(%panic_info);
    }));
}

fn pixel_format_from_options(args: PixelFormatArg) -> anyhow::Result<PixelFormat> {
    let depth = args.red_depth + args.green_depth + args.blue_depth;
    let bits_per_pixel = BitsPerPixel::from_pixel_depth(depth)?;

    let red_max = 2u16.pow(u32::from(args.red_depth)) - 1;
    let green_max = 2u16.pow(u32::from(args.green_depth)) - 1;
    let blue_max = 2u16.pow(u32::from(args.blue_depth)) - 1;

    let (red_shift, green_shift, blue_shift) = match args.color_order {
        ColorOrder::Rgb => (args.blue_depth + args.green_depth, args.blue_depth, 0),
        ColorOrder::Bgr => (0, args.red_depth, args.red_depth + args.green_depth),
    };

    Ok(PixelFormat {
        bits_per_pixel,
        depth,
        big_endian: args.big_endian,
        true_color: true,
        red_max,
        green_max,
        blue_max,
        red_shift,
        green_shift,
        blue_shift,
    })
}

fn args_to_session_options(args: Args) -> anyhow::Result<SessionOptions> {
    if args.desktop_size.is_some_and(|desktop_size| desktop_size.width == 0) {
        anyhow::bail!("desktop width can't be zero");
    }

    if args.desktop_size.is_some_and(|desktop_size| desktop_size.height == 0) {
        anyhow::bail!("desktop height can't be zero");
    }

    let pixel_format = if let Some(pixel_format_arg) = args.pixel_format {
        Some(pixel_format_from_options(pixel_format_arg)?)
    } else {
        None
    };

    Ok(SessionOptions {
        enable_cursor: !args.disable_cursor,
        enabled_encodings: args.enabled_encodings.0,
        enable_clipboard: !args.disable_clipboard,
        enable_extended_clipboard: !args.disable_extended_clipboard,
        requested_desktop_size: args.desktop_size,
        ultra_virtual_display: args.ultra_virtual_display,
        quality_mode: args.ard_quality_mode,
        resolution_quality: args.resolution_quality,
        source_pixel_format: pixel_format,
        is_vmrc: args.vmid.is_some(),
        request_shared_session: args.request_shared_session,
        sharing_approval_mode: args.sharing_approval_mode.0,
        idrac_command: args.idrac_command,
        wheel_speed_factor: args.wheel_speed_factor,
    })
}
