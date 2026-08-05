use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::Write as _;

use anyhow::Context as _;
use flate2::write::ZlibEncoder;
use ironrdp_cliprdr::backend::{ClipboardMessage as CliprdrMessage, CliprdrBackend};
use ironrdp_cliprdr::pdu::{ClipboardFormatId as RdpClipboardFormatId, FormatDataRequest, FormatDataResponse};
use ironvnc_clipboard_types::{Action, Clipboard, ClipboardFormat, ExtendedClipboard};
use ironvnc_core::cast_int;
use tracing::{debug, error, info, warn};

use crate::format::conversion::{convert_from_vnc, convert_to_vnc};
use crate::format::encoding::decode_formats;
use crate::proxy::ProxyImpl;
use crate::proxy::format_mapping::{ClientFormatsMapping, ServerFormatsMapping};

/// This setting will limit the size of the data sent to the client to 20MB.
const CLIENT_SIZE_LIMIT: usize = 1024 * 1024 * 20;

/// Extended clipboard proxy implementation. Uses rfbext clipboard messages to transfer data.
/// Implements TEXT, HTML, RTF and DIB VNC formats and all possible VNC clipboard actions.
/// (CAPS, REQUEST, NOTIFY, PROVIDE, PEEK).
pub(super) struct ExtendedProxyImpl {
    cliprdr: Box<dyn CliprdrBackend>,

    server_request_context: Option<ServerRequestContext>,
    client_request_context: Option<ClientRequestContext>,

    server_actions: BTreeSet<Action>,
    server_formats_limits: BTreeMap<ClipboardFormat, u32>,
}

impl ExtendedProxyImpl {
    pub(crate) fn new(cliprdr: Box<dyn CliprdrBackend>) -> Self {
        Self {
            cliprdr,
            server_request_context: None,
            client_request_context: None,
            server_actions: BTreeSet::new(),
            server_formats_limits: BTreeMap::new(),
        }
    }
}

impl ProxyImpl for ExtendedProxyImpl {
    fn on_process_cliprdr(&mut self, event: CliprdrMessage) -> anyhow::Result<Option<Clipboard>> {
        match event {
            CliprdrMessage::SendInitiateCopy(formats) => {
                let client_formats_mapping = ClientFormatsMapping::from_rdp_formats(&formats);

                let vnc_formats = client_formats_mapping.vnc_formats();

                debug!("Client clipboard has been updated with formats: {:?}", vnc_formats);

                self.server_request_context = Some(ServerRequestContext::new(client_formats_mapping));

                if self.server_actions.contains(&Action::Notify) {
                    Ok(Some(Clipboard::extended_notify(vnc_formats)))
                } else {
                    // If server do not support NOTIFY, we should send all formats at once by
                    // emulating request for all formats from the server.
                    self.on_process_vnc(Clipboard::extended_request(vnc_formats))
                }
            }
            CliprdrMessage::SendFormatData(response) => {
                if response.is_error() {
                    error!("Clipboard backend returned error on format data request (extended)");
                    return Ok(None);
                }

                let mut ctx = match self.server_request_context.take() {
                    Some(ctx) => ctx,
                    None => {
                        warn!("Received format data response, but context is not active");
                        return Ok(None);
                    }
                };

                let pending_format = match ctx.pending_format.take() {
                    Some(format) => format,
                    None => {
                        warn!("Received format data response, but there was no request to read it");
                        return Ok(None);
                    }
                };

                let mapped_format = match ctx.client_formats_mapping.get(pending_format) {
                    Some(format) => format,
                    None => {
                        error!("Received format data response, but there is no mapping for it");
                        return Ok(None);
                    }
                };

                debug!(
                    "Client clipboard returned `{:?}` data with size {}",
                    mapped_format.kind,
                    response.data().len()
                );

                let converted = convert_to_vnc(mapped_format.kind, pending_format, response.data())
                    .context("convert clipboard format from RDP to VNC")?;

                let size_u32: u32 =
                    cast_int!(converted.len(), "clipboard", "format length").context("invalid format length")?;

                if let Some(size_limit) = self.server_formats_limits.get(&pending_format).copied()
                    && size_u32 > size_limit
                {
                    warn!("Received format data response, but it exceeds server size limit for a format");
                    return Ok(None);
                }

                ctx.zlib_stream.write_all(&size_u32.to_be_bytes())?;
                ctx.zlib_stream.write_all(&converted)?;

                let next_format = ctx.prepare_next_format();

                if let Some(next_format) = next_format {
                    self.cliprdr
                        .on_format_data_request(FormatDataRequest { format: next_format });
                    // Return nothing, wait for the next interaction with the backend, keep
                    // current context active.
                    self.server_request_context = Some(ctx);
                    Ok(None)
                } else {
                    // All formats were queried, send response to the server.
                    let data = ctx.zlib_stream.finish()?;
                    let extended_message = Clipboard::extended_provide(data, ctx.returned_formats.clone());
                    Ok(Some(extended_message))
                }
            }
            CliprdrMessage::SendInitiatePaste(format) => {
                let ctx = match &mut self.client_request_context {
                    Some(ctx) => ctx,
                    None => {
                        warn!("Received initiate paste message, but context is not active");
                        self.cliprdr.on_format_data_response(FormatDataResponse::new_error());
                        return Ok(None);
                    }
                };

                let vnc_format = match ctx.server_formats_mapping.get(format) {
                    Some(format) => format,
                    None => {
                        error!("Cliprdr backend requested format that is not available");
                        self.cliprdr.on_format_data_response(FormatDataResponse::new_error());
                        return Ok(None);
                    }
                };

                debug!(
                    "Client clipboard has requested data from server: {:?}",
                    vnc_format.source_format
                );

                ctx.pending_format = Some(format);

                let extended_message = Clipboard::extended_request({
                    let mut formats = BTreeSet::new();
                    formats.insert(vnc_format.source_format);
                    formats
                });
                Ok(Some(extended_message))
            }
            CliprdrMessage::SendFileContentsRequest(_)
            | CliprdrMessage::SendFileContentsResponse(_)
            | CliprdrMessage::SendInitiateFileCopy(_) => {
                // File transfer via clipboard is not supported in VNC protocol.
                warn!("Clipboard file contents transfer is not supported, ignoring");
                Ok(None)
            }
            CliprdrMessage::Error(error) => {
                // We can't do much here, as VNC clipboard protocol does not support error
                // reporting.
                error!(error = %error, "Clipboard backend error (extended)");
                Ok(None)
            }
        }
    }

    fn on_process_vnc(&mut self, event: Clipboard) -> anyhow::Result<Option<Clipboard>> {
        let request = match &event {
            Clipboard::Text(_) => {
                error!("Can't process text-only clipboard after upgrade to extended clipboard");
                return Ok(None);
            }
            Clipboard::Extended(request) => request,
        };

        match request {
            ExtendedClipboard::Request { formats } => {
                debug!("Received extended clipboard request from server: {:?}", formats);

                let empty_response = || Ok(Some(Clipboard::extended_provide(Vec::new(), BTreeSet::new())));

                let rdp_format = if let Some(ctx) = &mut self.server_request_context {
                    // Prepare to sequentially request all requested formats from the
                    // clipboard backend.
                    ctx.requested_formats = formats.iter().copied().collect();

                    // Pop first format from the list and set is as pending
                    ctx.prepare_next_format()
                } else {
                    warn!("Received extended clipboard request from server, but context is not active");
                    // Return empty response, context is not active
                    return empty_response();
                };

                if let Some(rdp_format) = rdp_format {
                    // Request first format in list
                    self.cliprdr
                        .on_format_data_request(FormatDataRequest { format: rdp_format });
                    // Return nothing, wait for interaction with the backend
                    Ok(None)
                } else {
                    // Return empty response, no supported formats
                    warn!("Received clipboard request from server, but there are no supported formats");
                    self.server_request_context = None;
                    empty_response()
                }
            }
            ExtendedClipboard::Peek => {
                debug!("Received extended clipboard peek message from server");

                self.cliprdr.on_request_format_list();
                Ok(None)
            }
            ExtendedClipboard::Notify { formats } => {
                debug!("Received extended clipboard notify message from server: {:?}", formats);

                let ctx = ClientRequestContext::new(ServerFormatsMapping::from_vnc_formats(formats));

                let rdp_formats = ctx.server_formats_mapping.rdp_formats();

                self.client_request_context = Some(ctx);

                // Notify the backend about available formats
                self.cliprdr.on_remote_copy(&rdp_formats);

                Ok(None)
            }
            ExtendedClipboard::Provide { data, formats } => {
                debug!(
                    "Received extended clipboard data from server: {:?}; Size: {}",
                    formats,
                    data.len()
                );

                if data.len() > CLIENT_SIZE_LIMIT {
                    warn!("Received clipboard data from server, but it exceeds client size limit");
                    self.cliprdr.on_format_data_response(FormatDataResponse::new_error());
                    return Ok(None);
                }

                let ctx = match &mut self.client_request_context {
                    Some(ctx) => ctx,
                    None => {
                        warn!("Received clipboard data from server, but context is not active");
                        return Ok(None);
                    }
                };

                let rdp_format = if let Some(ctx) = ctx.pending_format.take() {
                    ctx
                } else {
                    warn!("Received clipboard data from server, but there is no pending format");
                    self.cliprdr.on_format_data_response(FormatDataResponse::new_error());
                    return Ok(None);
                };

                let mapping = match ctx.server_formats_mapping.get(rdp_format) {
                    Some(format) => format,
                    None => {
                        error!("Received clipboard data from server, but there is no mapping for it");
                        self.cliprdr.on_format_data_response(FormatDataResponse::new_error());
                        return Ok(None);
                    }
                };

                let decoded_formats = decode_formats(formats, data)?;

                let decoded = match decoded_formats.get(&mapping.source_format) {
                    Some(data) => data,
                    None => {
                        error!("Received clipboard data from server, but there is no data for it");
                        self.cliprdr.on_format_data_response(FormatDataResponse::new_error());
                        return Ok(None);
                    }
                };

                let response = match convert_from_vnc(mapping.source_format, mapping.target_kind, decoded) {
                    Ok(data) => FormatDataResponse::new_data(data),
                    Err(error) => {
                        error!(error = %error, "Failed to convert clipboard format from VNC to RDP");
                        FormatDataResponse::new_error()
                    }
                };
                self.cliprdr.on_format_data_response(response);

                Ok(None)
            }
            ExtendedClipboard::Capabilities { formats, actions } => {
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
                self.server_actions = BTreeSet::from_iter(actions.iter().copied());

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

                Ok(Some(response))
            }
        }
    }
}

struct ServerRequestContext {
    client_formats_mapping: ClientFormatsMapping,
    requested_formats: VecDeque<ClipboardFormat>,
    pending_format: Option<ClipboardFormat>,
    returned_formats: BTreeSet<ClipboardFormat>,
    zlib_stream: ZlibEncoder<Vec<u8>>,
}

impl ServerRequestContext {
    pub(crate) fn new(client_formats_mapping: ClientFormatsMapping) -> Self {
        Self {
            client_formats_mapping,
            requested_formats: VecDeque::new(),
            pending_format: None,
            returned_formats: BTreeSet::new(),
            zlib_stream: ZlibEncoder::new(Vec::new(), flate2::Compression::default()),
        }
    }

    fn prepare_next_format(&mut self) -> Option<RdpClipboardFormatId> {
        loop {
            // NOTE: Order is important here, as we want to return formats in the same order
            // as flags are placed in the `returned_formats` field.
            if let Some(format) = self.requested_formats.pop_front() {
                let rdp_format = self.client_formats_mapping.get(format);

                if let Some(rdp_format) = rdp_format {
                    self.pending_format = Some(format);
                    self.returned_formats.insert(format);
                    return Some(rdp_format.id);
                }

                // Skip not mapped formats.
                continue;
            } else {
                // No formats left in list.
                break None;
            }
        }
    }
}

struct ClientRequestContext {
    server_formats_mapping: ServerFormatsMapping,
    pending_format: Option<RdpClipboardFormatId>,
}

impl ClientRequestContext {
    pub(crate) fn new(server_formats_mapping: ServerFormatsMapping) -> Self {
        Self {
            server_formats_mapping,
            pending_format: None,
        }
    }
}
