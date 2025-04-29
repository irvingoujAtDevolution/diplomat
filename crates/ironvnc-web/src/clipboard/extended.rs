use std::collections::{BTreeMap, BTreeSet};

use anyhow::Context;
use ironvnc::core::cast_int;
use ironvnc_clipboard::format::FormatKind;
use ironvnc_clipboard::format::conversion::{convert_from_vnc, convert_to_vnc};
use ironvnc_clipboard::format::encoding::{compress_formats, decode_formats};
use ironvnc_clipboard_types::{Action, Clipboard, ClipboardFormat, ExtendedClipboard};

use crate::clipboard::format::{ClientFormatsMapping, ServerFormatsMapping, format_kind_to_mime, mime_to_format_kind};
use crate::clipboard::{ClipboardData, ClipboardItem, VncClipboardBackendImpl, VncWebClipboardCtx};

/// This setting will limit the size of the data sent to the client to 20MB.
const CLIENT_SIZE_LIMIT: usize = 1024 * 1024 * 20;

/// Extended clipboard backend.
pub struct ExtendedClipboardBackend {
    pub(super) server_actions: BTreeSet<Action>,
    pub(super) server_formats_limits: BTreeMap<ClipboardFormat, u32>,
}

impl VncClipboardBackendImpl for ExtendedClipboardBackend {
    fn on_process_clipboard_pdu(&mut self, ctx: &mut VncWebClipboardCtx, pdu: Clipboard) -> anyhow::Result<()> {
        match pdu {
            Clipboard::Text(_) => {
                warn!("Received text clipboard message, but extended clipboard was negotiated, skipping...");
                return Ok(());
            }
            Clipboard::Extended(ExtendedClipboard::Capabilities { formats, actions }) => {
                info!(
                    "Negotiated extended clipboard mode! Supported formats: {:?}; Supported server actions: {:?}",
                    formats, actions
                );

                let server_formats_limits = BTreeMap::from_iter(formats.iter().filter_map(|(format, limit)| {
                    if *limit == 0 {
                        return None;
                    }

                    Some((*format, *limit))
                }));

                self.server_formats_limits = server_formats_limits;
                self.server_actions = BTreeSet::from_iter(actions);

                let mut formats = BTreeMap::new();

                formats.insert(ClipboardFormat::Text, 0u32);
                formats.insert(ClipboardFormat::HTML, 0u32);
                formats.insert(ClipboardFormat::RTF, 0u32);
                formats.insert(ClipboardFormat::DIB, 0u32);

                let actions = {
                    let mut actions = BTreeSet::new();
                    actions.insert(Action::Capabilities);
                    actions.insert(Action::Request);
                    actions.insert(Action::Peek);
                    actions.insert(Action::Notify);
                    actions.insert(Action::Provide);

                    actions
                };

                let response = Clipboard::extended_capabilities(actions, formats);

                ctx.send_extended_clipboard_pdu(response)?;
            }
            Clipboard::Extended(ExtendedClipboard::Peek) => {
                ctx.on_force_clipboard_update();
            }
            Clipboard::Extended(ExtendedClipboard::Provide { data, formats }) => {
                if data.len() > CLIENT_SIZE_LIMIT {
                    warn!("Received clipboard data from server, but it exceeds client size limit");
                    return Ok(());
                }

                let decoded_formats = decode_formats(&formats, &data)?;

                let format_mapping = ServerFormatsMapping::new(formats);
                let mut clipboard_data = ClipboardData::new();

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

                    let item = match convert_from_vnc(mapped_format, target_format, decoded) {
                        Ok(data) => {
                            if target_format == FormatKind::ImagePng {
                                ClipboardItem::new_binary(mime, data)
                            } else {
                                let text_data = if data.last() == Some(&0) {
                                    &data[..data.len() - 1]
                                } else {
                                    &data
                                };

                                ClipboardItem::new_text(mime, String::from_utf8_lossy(text_data).to_string())
                            }
                        }
                        Err(error) => {
                            error!(error = %error, "Failed to convert VNC clipboard format into its MIME representation");
                            continue;
                        }
                    };

                    clipboard_data.add(item);
                }

                ctx.on_remote_clipboard_changed(clipboard_data);
            }
            Clipboard::Extended(ExtendedClipboard::Notify { formats }) => {
                // Request all formats from the server right away
                ctx.send_extended_clipboard_pdu(Clipboard::extended_request(formats))?;
            }
            Clipboard::Extended(ExtendedClipboard::Request { formats }) => {
                let empty_response = Clipboard::extended_provide(Vec::new(), BTreeSet::new());

                let clipboard_data = match ctx.local_clipboard.as_ref() {
                    Some(clipboard_data) => clipboard_data,
                    None => {
                        ctx.send_extended_clipboard_pdu(empty_response)?;
                        return Ok(());
                    }
                };

                let format_mapping = ClientFormatsMapping::new(
                    clipboard_data
                        .items()
                        .iter()
                        .filter_map(|item| mime_to_format_kind(&item.mime_type)),
                );

                let mut response_formats = BTreeSet::new();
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

                    let item = match clipboard_data.items().iter().find(|item| item.mime_type == mime) {
                        Some(item) => item,
                        None => {
                            warn!("Server requested format which is not available in the local clipboard");
                            continue;
                        }
                    };

                    let converted = match convert_to_vnc(mapped_kind, format, item.value.as_bytes()) {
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

                    response_formats.insert(format);
                    converted_formats.push(converted);
                }

                let compressed = compress_formats(converted_formats.into_iter())?;

                ctx.send_extended_clipboard_pdu(Clipboard::extended_provide(compressed, response_formats))?;
            }
        }

        Ok(())
    }

    fn on_local_clipboard_changed(
        &mut self,
        ctx: &mut VncWebClipboardCtx,
        clipboard_data: ClipboardData,
    ) -> anyhow::Result<()> {
        ctx.local_clipboard = Some(clipboard_data.clone());

        let format_mapping = ClientFormatsMapping::new(
            clipboard_data
                .items()
                .iter()
                .filter_map(|item| mime_to_format_kind(&item.mime_type)),
        );

        let formats = format_mapping.vnc_formats();

        if self.server_actions.contains(&Action::Notify) {
            ctx.send_extended_clipboard_pdu(Clipboard::extended_notify(formats))?;
        } else {
            // Emulate request message, if the "NOTIFY" action is not supported.
            self.on_process_clipboard_pdu(ctx, Clipboard::extended_request(formats))?;
        }

        ctx.on_remote_received_format_list();

        Ok(())
    }
}
