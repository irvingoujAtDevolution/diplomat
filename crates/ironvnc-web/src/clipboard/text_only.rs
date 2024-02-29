use anyhow::Context;
use ironvnc::core::VncStr;
use ironvnc::rfc6143_pdu::clipboard::{FormatsFlags, VncClipboard};
use ironvnc_clipboard::format::conversion::convert_to_vnc;

use crate::clipboard::format::{format_kind_to_mime, mime_to_format_kind, ClientFormatsMapping, MIME_TEXT};
use crate::clipboard::transaction::ClipboardContent;
use crate::clipboard::{ClipboardTransaction, VncClipboardBackendImpl, VncWebClipboardCtx};

/// Text-only clipboard backend.
pub struct TextOnlyClipboardBackend;

impl VncClipboardBackendImpl for TextOnlyClipboardBackend {
    fn on_process_clipboard_pdu(&mut self, ctx: &mut VncWebClipboardCtx, pdu: VncClipboard<'_>) -> anyhow::Result<()> {
        match pdu {
            VncClipboard::Text(text) => {
                let mut transaction = ClipboardTransaction::new();
                transaction.add_content(ClipboardContent::new_text(MIME_TEXT, &text.to_string()));
                ctx.on_remote_clipboard_changed(transaction);
            }
            VncClipboard::Extended(_) => {
                warn!("Received extended clipboard message, but extended clipboard was not negotiated, skipping...");
            }
        }

        Ok(())
    }

    fn on_local_clipboard_changed(
        &mut self,
        ctx: &mut VncWebClipboardCtx,
        transaction: ClipboardTransaction,
    ) -> anyhow::Result<()> {
        ctx.local_clipboard = Some(transaction.clone());

        // We need to use format mapping here to allow sending HTML as text even in
        // text-only clipboard mode.
        let format_mapping = ClientFormatsMapping::new(
            transaction
                .contents()
                .iter()
                .filter_map(|content| mime_to_format_kind(content.mime_type())),
        );

        if let Some(source_format) = format_mapping.get(FormatsFlags::TEXT) {
            let mime = match format_kind_to_mime(source_format) {
                Some(mime) => mime,
                None => {
                    error!("Failed to map {source_format:?} to MIME format");
                    return Ok(());
                }
            };

            let content = transaction
                .contents()
                .iter()
                .find(|content| content.mime_type() == mime);

            if let Some(content) = content {
                let data = convert_to_vnc(source_format, FormatsFlags::TEXT, content.value().as_bytes())
                    .context("Text-only format conversion failed")?;

                let vnc_str = VncStr::from_bytes(data).to_owned();
                ctx.send_text_clipboard_pdu(vnc_str)?;
            }
        }

        ctx.on_remote_received_format_list();

        Ok(())
    }
}
