use std::collections::{BTreeMap, VecDeque};
use std::io::{Read, Write};

use anyhow::Context;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use ironrdp_cliprdr::backend::{ClipboardMessage as CliprdrMessage, CliprdrBackend};
use ironrdp_cliprdr::pdu::{ClipboardFormatId as RdpClipboardFormatId, FormatDataRequest, FormatDataResponse};
use ironvnc_core::{cast_int, VncVec};
use ironvnc_rfc6143_pdu::clipboard::{
    ActionsFlags, ClipboardFormat, ExtendedClipboard, FormatsFlags, OwnedVncClipboard, VncClipboard,
};
use tracing::{debug, error, info, warn};

use crate::proxy::format_conversion::{convert_rdp_to_vnc, convert_vnc_to_rdp};
use crate::proxy::format_mapping::{ClientFormatsMapping, ServerFormatsMapping};
use crate::proxy::ProxyImpl;

/// This setting will limit the size of the data sent to the client to 20MB.
const CLIENT_SIZE_LIMIT: usize = 1024 * 1024 * 20;

/// Extended clipboard proxy implementation. Uses rfbext clipboard messages to transfer data.
/// Implements TEXT, HTML, RTF and DIB VNC formats and all possible VNC clipboard actions.
/// (CAPS, REQUEST, NOTIFY, PROVIDE, PEEK).
pub struct ExtendedProxyImpl {
    cliprdr: Box<dyn CliprdrBackend>,

    server_request_context: Option<ServerRequestContext>,
    client_request_context: Option<ClientRequestContext>,

    server_actions: ActionsFlags,
    server_formats_limits: BTreeMap<FormatsFlags, u32>,
}

impl ExtendedProxyImpl {
    pub(crate) fn new(cliprdr: Box<dyn CliprdrBackend>) -> Self {
        Self {
            cliprdr,
            server_request_context: None,
            client_request_context: None,
            server_actions: ActionsFlags::empty(),
            server_formats_limits: BTreeMap::new(),
        }
    }
}

impl ProxyImpl for ExtendedProxyImpl {
    fn on_process_cliprdr(&mut self, event: CliprdrMessage) -> anyhow::Result<Option<OwnedVncClipboard>> {
        match event {
            CliprdrMessage::SendInitiateCopy(formats) => {
                let client_formats_mapping = ClientFormatsMapping::from_rdp_formats(&formats);

                let vnc_formats = client_formats_mapping.vnc_formats();

                debug!("Client clipboard has been updated with formats: {:?}", vnc_formats);

                self.server_request_context = Some(ServerRequestContext::new(client_formats_mapping));

                if self.server_actions.contains(ActionsFlags::NOTIFY) {
                    let extended_message = ExtendedClipboard::Notify { formats: vnc_formats };
                    Ok(Some(VncClipboard::Extended(extended_message)))
                } else {
                    // If server do not support NOTIFY, we should send all formats at once by
                    // emulating request for all formats from the server.
                    self.on_process_vnc(VncClipboard::Extended(ExtendedClipboard::Request {
                        formats: vnc_formats,
                    }))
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

                let converted = convert_rdp_to_vnc(mapped_format.kind, response.data())
                    .context("convert clipboard format from RDP to VNC")?;

                let size_u32: u32 =
                    cast_int!(converted.len(), "clipboard", "format length").context("invalid format length")?;

                if let Some(size_limit) = self.server_formats_limits.get(&pending_format).copied() {
                    if size_u32 > size_limit {
                        warn!("Received format data response, but it exceeds server size limit for a format");
                        return Ok(None);
                    }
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
                    let extended_message = ExtendedClipboard::Provide {
                        data: VncVec::from_bytes(data),
                        formats: ctx.returned_formats,
                    };
                    Ok(Some(VncClipboard::Extended(extended_message)))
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

                let extended_message = ExtendedClipboard::Request {
                    formats: vnc_format.source_format,
                };
                Ok(Some(VncClipboard::Extended(extended_message)))
            }
            CliprdrMessage::Error(error) => {
                // We can't do much here, as VNC clipboard protocol does not support error
                // reporting.
                error!(error = %error, "Clipboard backend error (extended)");
                Ok(None)
            }
        }
    }

    fn on_process_vnc(&mut self, event: VncClipboard<'_>) -> anyhow::Result<Option<OwnedVncClipboard>> {
        let request = match &event {
            VncClipboard::Text(_) => {
                error!("Can't process text-only clipboard after upgrade to extended clipboard");
                return Ok(None);
            }
            VncClipboard::Extended(request) => request,
        };

        match request {
            ExtendedClipboard::Request { formats } => {
                debug!("Received extended clipboard request from server: {:?}", formats);

                let empty_response = || {
                    Ok(Some(VncClipboard::Extended(ExtendedClipboard::Provide {
                        data: VncVec::from_bytes(Vec::new()),
                        formats: FormatsFlags::empty(),
                    })))
                };

                let rdp_format = if let Some(ctx) = &mut self.server_request_context {
                    // Prepare to sequentially request all requested formats from the
                    // clipboard backend.
                    ctx.requested_formats = formats.iter().collect();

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

                let ctx = ClientRequestContext::new(ServerFormatsMapping::from_vnc_formats(*formats));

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
                    data.as_bytes().len()
                );

                if data.as_bytes().len() > CLIENT_SIZE_LIMIT {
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

                let decoded_formats = decode_formats(*formats, data.as_bytes())?;

                let decoded = match decoded_formats.get(&mapping.source_format) {
                    Some(data) => data,
                    None => {
                        error!("Received clipboard data from server, but there is no data for it");
                        self.cliprdr.on_format_data_response(FormatDataResponse::new_error());
                        return Ok(None);
                    }
                };

                let response = match convert_vnc_to_rdp(mapping.source_format, mapping.target_kind, decoded) {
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
                    Some((FormatsFlags::from(*format), *limit))
                }));

                self.server_formats_limits = server_formats_limits;
                self.server_actions = *actions;

                let mut formats = BTreeMap::new();

                formats.insert(ClipboardFormat::new(FormatsFlags::TEXT.bits()).unwrap(), 0u32);
                formats.insert(ClipboardFormat::new(FormatsFlags::HTML.bits()).unwrap(), 0u32);
                formats.insert(ClipboardFormat::new(FormatsFlags::RTF.bits()).unwrap(), 0u32);
                formats.insert(ClipboardFormat::new(FormatsFlags::DIB.bits()).unwrap(), 0u32);

                let response = VncClipboard::Extended(ExtendedClipboard::Capabilities {
                    formats,
                    actions: ActionsFlags::CAPS
                        | ActionsFlags::REQUEST
                        | ActionsFlags::PEEK
                        | ActionsFlags::NOTIFY
                        | ActionsFlags::PROVIDE,
                });

                Ok(Some(response))
            }
        }
    }
}

struct ServerRequestContext {
    client_formats_mapping: ClientFormatsMapping,
    requested_formats: VecDeque<FormatsFlags>,
    pending_format: Option<FormatsFlags>,
    returned_formats: FormatsFlags,
    zlib_stream: ZlibEncoder<Vec<u8>>,
}

impl ServerRequestContext {
    pub fn new(client_formats_mapping: ClientFormatsMapping) -> Self {
        Self {
            client_formats_mapping,
            requested_formats: VecDeque::new(),
            pending_format: None,
            returned_formats: FormatsFlags::empty(),
            zlib_stream: ZlibEncoder::new(Vec::new(), flate2::Compression::default()),
        }
    }
}

impl ServerRequestContext {
    fn prepare_next_format(&mut self) -> Option<RdpClipboardFormatId> {
        loop {
            // NOTE: Order is important here, as we want to return formats in the same order
            // as flags are placed in the `returned_formats` field.
            if let Some(format) = self.requested_formats.pop_front() {
                let rdp_format = self.client_formats_mapping.get(format);

                if let Some(rdp_format) = rdp_format {
                    self.pending_format = Some(format);
                    self.returned_formats |= format;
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
    pub fn new(server_formats_mapping: ServerFormatsMapping) -> Self {
        Self {
            server_formats_mapping,
            pending_format: None,
        }
    }
}

/// Decodes zlib stream with VNC format data.
fn decode_formats(format_flags: FormatsFlags, data: &[u8]) -> anyhow::Result<BTreeMap<FormatsFlags, Vec<u8>>> {
    let mut formats = BTreeMap::new();
    let mut decoder = ZlibDecoder::new(data);

    for format_flag in format_flags.iter() {
        let mut size_be = [0u8; 4];
        decoder.read_exact(&mut size_be).context("failed to read format size")?;
        let size = u32::from_be_bytes(size_be);

        let mut buf = vec![0u8; cast_int!(size, "clipboard::decode_formats", "format size")?];
        decoder.read_exact(&mut buf).context("failed to read format data")?;

        formats.insert(format_flag, buf);
    }

    Ok(formats)
}
