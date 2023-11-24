use anyhow::Context as _;
use ironard_pdu::{ArdAutoFrameUpdate, ArdDisplayInfo2, ArdSetDisplay};
use ironvnc::pdu::encoding::Encoding;
use ironvnc::pdu::server::{FramebufferUpdate, MandatoryServerMessageContext};
use ironvnc_async::framed::Framed;
use ironvnc_async::transport::ErasedReadWrite;
use ironvnc_graphics::Color;
use ironvnc_softbuffer::FrontendHandle;

use crate::session::{send_message, SessionContext};

const ARD_GLOBAL_SCREEN_ID: u32 = 0;

async fn receive_ard_display_info2(
    framed: &mut Framed<ErasedReadWrite>,
    message_ctx: &MandatoryServerMessageContext<'_>,
) -> anyhow::Result<ArdDisplayInfo2> {
    // Read exactly one frameupdate message containing a single rectangle using the ARD_DISPLAY_INFO_ID_2 Pseudo-encoding.

    let frame;
    let update = {
        use ironvnc::pdu::{PduDecodeWithContext as _, PduWithContext as _};

        frame = framed
            .read_frame(|src| FramebufferUpdate::<'_>::find_frame_length(src, message_ctx))
            .await
            .context("read initial framebuffer update")?
            .context("end of stream")?;
        trace!(length = frame.len(), "Frame received");

        let message =
            FramebufferUpdate::decode_with_context(&frame, message_ctx).context("decode initial framebuffer update")?;
        trace!(?message, "Received");

        message
    };

    // Decode the ARD_DISPLAY_INFO_ID_2 rectangle.

    {
        use ironard_pdu::ArdDisplayInfoId2;
        use ironvnc::pdu::PduDecode as _;

        let rectangle = update
            .rectangles
            .first()
            .context("no rectangle in first framebuffer update message")?;

        let encoding_payload = ArdDisplayInfoId2::unpack_payload(
            &rectangle.encoding_data,
            &message_ctx.pixel_format,
            rectangle.header.width,
            rectangle.header.height,
        )?;

        let display_info2 = ArdDisplayInfo2::decode(encoding_payload)?;

        Ok(display_info2)
    }
}

struct ArdDisplaySelected {
    screen_id: u32,
    width: u16,
    height: u16,
    scale_factor: f64,
}

fn select_ard_display(display_info2: ArdDisplayInfo2, ard_display_id: Option<u32>) -> ArdDisplaySelected {
    if let Some(display) = ard_display_id.and_then(|ard_display_id| {
        display_info2
            .displays
            .iter()
            .find(|display| display.id == ard_display_id)
    }) {
        ArdDisplaySelected {
            screen_id: display.id,
            width: display.backing_right - display.backing_left,
            height: display.backing_bottom - display.backing_top,
            scale_factor: display.backing_scale_factor,
        }
    } else {
        // Fallback to the global screen.

        // This scale factor determination is the same that is used in FreeVNC
        // https://github.com/Devolutions/freevnc/blob/996306be260ae6bbd59156d2ac2a17fc05613cea/libfreevnc/update.c#L2013
        let scale_factor = if display_info2.global_backing_width > display_info2.global_display_width {
            2.0
        } else {
            1.0
        };

        ArdDisplaySelected {
            screen_id: ARD_GLOBAL_SCREEN_ID,
            width: display_info2.global_backing_width,
            height: display_info2.global_backing_height,
            scale_factor,
        }
    }
}

pub async fn ard_session_setup(
    session_ctx: &mut SessionContext,
    message_ctx: &MandatoryServerMessageContext<'_>,
    framed: &mut Framed<ErasedReadWrite>,
    frontend_handle: &FrontendHandle,
    ard_display_id: Option<u32>,
) -> anyhow::Result<()> {
    let ard_display_info2 = receive_ard_display_info2(framed, message_ctx).await?;
    debug!(%ard_display_info2);

    let ArdDisplaySelected {
        screen_id,
        width,
        height,
        scale_factor,
    } = select_ard_display(ard_display_info2, ard_display_id);

    info!(
        screen_id,
        width,
        height,
        scale_factor = format!("{scale_factor:.2}"),
        "Select ARD screen"
    );

    frontend_handle.emit_window_resizable(true);

    frontend_handle.emit_resolution_change(u32::from(width), u32::from(height));

    session_ctx.framebuffer.reset_with_color(width, height, Color::DARK);

    session_ctx.server_scale_factor = 1.0 / scale_factor;

    let ard_set_display = ArdSetDisplay {
        global: screen_id == ARD_GLOBAL_SCREEN_ID,
        reserved: 0,
        screen_id,
    };

    send_message(framed, &ard_set_display)
        .await
        .context("Failed to send ArdSetDisplay message")?;

    let ard_auto_frame_update = ArdAutoFrameUpdate {
        enabled: true,
        interval: 0,
        x_pos: 0,
        y_pos: 0,
        width: session_ctx.framebuffer.width(),
        height: session_ctx.framebuffer.height(),
    };

    send_message(framed, &ard_auto_frame_update)
        .await
        .context("Failed to send ArdAutoFrameUpdate")?;

    session_ctx.auto_frame_update = true;

    Ok(())
}
