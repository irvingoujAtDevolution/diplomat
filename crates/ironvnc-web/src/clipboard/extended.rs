use std::collections::BTreeMap;

use anyhow::Context;
use ironvnc::core::{cast_int, VncVec};
use ironvnc::rfc6143_pdu::clipboard::{ActionsFlags, ClipboardFormat, ExtendedClipboard, FormatsFlags, VncClipboard};
use ironvnc_clipboard::format::conversion::{convert_from_vnc, convert_to_vnc};
use ironvnc_clipboard::format::encoding::{compress_formats, decode_formats};
use ironvnc_clipboard::format::FormatKind;

use crate::clipboard::format::{format_kind_to_mime, mime_to_format_kind, ClientFormatsMapping, ServerFormatsMapping};
use crate::clipboard::transaction::ClipboardContent;
use crate::clipboard::{ClipboardTransaction, VncClipboardBackendImpl, VncWebClipboardCtx};

/// This setting will limit the size of the data sent to the client to 20MB.
const CLIENT_SIZE_LIMIT: usize = 1024 * 1024 * 20;

/// Extended clipboard backend.
pub struct ExtendedClipboardBackend {
    pub(super) server_actions: ActionsFlags,
    pub(super) server_formats_limits: BTreeMap<FormatsFlags, u32>,
}

impl VncClipboardBackendImpl for ExtendedClipboardBackend {
    fn on_process_clipboard_pdu(&mut self, ctx: &mut VncWebClipboardCtx, pdu: VncClipboard<'_>) -> anyhow::Result<()> {
        match pdu {
            VncClipboard::Text(_) => {
                warn!("Received text clipboard message, but extended clipboard was negotiated, skipping...");
                return Ok(());
            }
            VncClipboard::Extended(ExtendedClipboard::Capabilities { formats, actions }) => {
                info!(
                    "Negotiated extended clipboard mode! Supported formats: {:?}; Supported server actions: {:?}",
                    formats, actions
                );

                let server_formats_limits = BTreeMap::from_iter(formats.iter().filter_map(|(format, limit)| {
                    if *limit == 0 {
                        return None;
                    }
                    Some((FormatsFlags::from(*format), *limit))
                }));

                self.server_formats_limits = server_formats_limits;
                self.server_actions = actions;

                let mut formats = BTreeMap::new();

                formats.insert(ClipboardFormat::new(FormatsFlags::TEXT.bits()).unwrap(), 0u32);
                formats.insert(ClipboardFormat::new(FormatsFlags::HTML.bits()).unwrap(), 0u32);
                formats.insert(ClipboardFormat::new(FormatsFlags::RTF.bits()).unwrap(), 0u32);
                formats.insert(ClipboardFormat::new(FormatsFlags::DIB.bits()).unwrap(), 0u32);

                let response = ExtendedClipboard::Capabilities {
                    formats,
                    actions: ActionsFlags::CAPS
                        | ActionsFlags::REQUEST
                        | ActionsFlags::PEEK
                        | ActionsFlags::NOTIFY
                        | ActionsFlags::PROVIDE,
                };

                ctx.send_extended_clipboard_pdu(response)?;
            }
            VncClipboard::Extended(ExtendedClipboard::Peek) => {
                ctx.on_force_clipboard_update();
            }
            VncClipboard::Extended(ExtendedClipboard::Provide { data, formats }) => {
                if data.as_bytes().len() > CLIENT_SIZE_LIMIT {
                    warn!("Received clipboard data from server, but it exceeds client size limit");
                    return Ok(());
                }

                let format_mapping = ServerFormatsMapping::new(formats);
                let mut transaction = ClipboardTransaction::new();

                let decoded_formats = decode_formats(formats, data.as_bytes())?;

                for target_format in format_mapping.format_kinds() {
                    let mime = match format_kind_to_mime(target_format) {
                        Some(mime) => mime,
                        None => {
                            error!("Failed to map {target_format:?} to MIME format");
                            continue;
                        }
                    };

                    let mapped_format = format_mapping
                        .get(target_format)
                        .expect("BUG: Mapping should contain all formats from format_kinds()");

                    let decoded = match decoded_formats.get(&mapped_format) {
                        Some(data) => data.as_slice(),
                        None => {
                            warn!("Received clipboard data from server, but there is no data for it");
                            continue;
                        }
                    };

                    let content = match convert_from_vnc(mapped_format, target_format, decoded) {
                        Ok(data) => {
                            if target_format == FormatKind::ImagePng {
                                ClipboardContent::new_binary(mime, data.as_slice())
                            } else {
                                let text_data = if data.last() == Some(&0) {
                                    &data[..data.len() - 1]
                                } else {
                                    &data
                                };

                                ClipboardContent::new_text(mime, &String::from_utf8_lossy(text_data))
                            }
                        }
                        Err(error) => {
                            error!(error = %error, "Failed to convert VNC clipboard format into its MIME representation");
                            continue;
                        }
                    };

                    transaction.add_content(content);
                }

                ctx.on_remote_clipboard_changed(transaction);
            }
            VncClipboard::Extended(ExtendedClipboard::Notify { formats }) => {
                // Request all formats from the server right away
                ctx.send_extended_clipboard_pdu(ExtendedClipboard::Request { formats })?;
            }
            VncClipboard::Extended(ExtendedClipboard::Request { formats }) => {
                let empty_response = ExtendedClipboard::Provide {
                    data: VncVec::from_bytes(Vec::new()),
                    formats: FormatsFlags::empty(),
                };

                let transaction = match ctx.local_clipboard.as_ref() {
                    Some(transaction) => transaction,
                    None => {
                        ctx.send_extended_clipboard_pdu(empty_response)?;
                        return Ok(());
                    }
                };

                let format_mapping = ClientFormatsMapping::new(
                    transaction
                        .contents()
                        .iter()
                        .filter_map(|content| mime_to_format_kind(content.mime_type())),
                );

                let mut response_formats = FormatsFlags::empty();
                let mut converted_formats = Vec::new();

                for format in formats.into_iter() {
                    let mapped_kind = match format_mapping.get(format) {
                        Some(kind) => kind,
                        None => {
                            warn!("Server requested format which is not available in the local clipboard");
                            continue;
                        }
                    };

                    let mime = match format_kind_to_mime(mapped_kind) {
                        Some(mime) => mime,
                        None => {
                            warn!("Failed to map {mapped_kind:?} to MIME format");
                            continue;
                        }
                    };

                    let content = match transaction
                        .contents()
                        .iter()
                        .find(|content| content.mime_type() == mime)
                    {
                        Some(content) => content,
                        None => {
                            warn!("Server requested format which is not available in the local clipboard");
                            continue;
                        }
                    };

                    let converted = match convert_to_vnc(mapped_kind, format, content.value().as_bytes()) {
                        Ok(data) => data,
                        Err(error) => {
                            error!(error = %error, "Failed to convert MIME clipboard format to its VNC representation");
                            continue;
                        }
                    };

                    let size_u32: u32 =
                        cast_int!(converted.len(), "clipboard", "format length").context("invalid format length")?;

                    if let Some(size_limit) = self.server_formats_limits.get(&format).copied() {
                        if !((size_u32 <= size_limit) || size_limit == 0) {
                            warn!("Can't send {mime} format because its size exceeds server size limit for a format");
                            return Ok(());
                        }
                    }

                    response_formats |= format;
                    converted_formats.push(converted);
                }

                let compressed = compress_formats(converted_formats.into_iter())?;

                ctx.send_extended_clipboard_pdu(ExtendedClipboard::Provide {
                    data: VncVec::from_bytes(compressed),
                    formats: response_formats,
                })?;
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

        let format_mapping = ClientFormatsMapping::new(
            transaction
                .contents()
                .iter()
                .filter_map(|content| mime_to_format_kind(content.mime_type())),
        );

        let formats = format_mapping.vnc_formats();

        if self.server_actions.contains(ActionsFlags::NOTIFY) {
            ctx.send_extended_clipboard_pdu(ExtendedClipboard::Notify { formats })?;
        } else {
            // Emulate request message, if the "NOTIFY" action is not supported.
            self.on_process_clipboard_pdu(ctx, VncClipboard::Extended(ExtendedClipboard::Request { formats }))?;
        }

        ctx.on_remote_received_format_list();

        Ok(())
    }
}
