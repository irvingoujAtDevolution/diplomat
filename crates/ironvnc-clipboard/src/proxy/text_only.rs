use ironrdp_cliprdr::backend::{ClipboardMessage as CliprdrMessage, CliprdrBackend};
use ironrdp_cliprdr::pdu::{
    ClipboardFormat as RdpClipboardFormat, ClipboardFormatId as RdpClipboardFormatId, FormatDataRequest,
    FormatDataResponse, OwnedFormatDataResponse,
};
use ironvnc_clipboard_types::Clipboard;
use tracing::{debug, error, warn};

use crate::proxy::ProxyImpl;
use crate::{utf8_to_utf16_lossy, utf16_to_utf8_lossy};

/// Simple text-only clipboard proxy implementation. Uses rfc6143 clipboard messages to transfer
/// data between client and server.
pub(super) struct TextOnlyProxyImpl {
    cliprdr: Box<dyn CliprdrBackend>,
    pending_format_data_response: Option<OwnedFormatDataResponse>,
}

impl TextOnlyProxyImpl {
    pub(super) fn new(cliprdr: Box<dyn CliprdrBackend>) -> Self {
        Self {
            cliprdr,
            pending_format_data_response: None,
        }
    }
}

impl ProxyImpl for TextOnlyProxyImpl {
    fn on_process_cliprdr(&mut self, event: CliprdrMessage) -> anyhow::Result<Option<Clipboard>> {
        match event {
            CliprdrMessage::SendInitiateCopy(formats) => {
                let client_has_text: bool = formats
                    .iter()
                    .any(|format| format.id == RdpClipboardFormatId::CF_UNICODETEXT);

                // Request text from cliprdr backend, it should be returned on the next
                // `process_cliprdr_message` call.
                if client_has_text {
                    debug!("Client clipboard has been updated, requesting text from backend");

                    self.cliprdr.on_format_data_request(FormatDataRequest {
                        format: RdpClipboardFormatId::CF_UNICODETEXT,
                    });
                }
                Ok(None)
            }
            CliprdrMessage::SendFormatData(response) => {
                if response.is_error() {
                    error!("Cliprdr backend returned error while querying for text");

                    // Nothing to return to the server.
                    return Ok(None);
                }

                debug!("Client clipboard returned text data, sending to remote");

                // NOTE: We don't need to include null terminator for non-extended clipboard
                // messages.
                let utf8 = utf16_to_utf8_lossy(response.data(), false)?;

                Ok(Some(Clipboard::new_text(String::from_utf8_lossy(&utf8).to_string())))
            }
            CliprdrMessage::SendInitiatePaste(format) => {
                if format == RdpClipboardFormatId::CF_UNICODETEXT {
                    debug!("Client clipboard requested text paste, sending to backend");

                    if let Some(response) = self.pending_format_data_response.take() {
                        self.cliprdr.on_format_data_response(response);
                    }
                }

                Ok(None)
            }
            CliprdrMessage::SendFileContentsRequest(_)
            | CliprdrMessage::SendFileContentsResponse(_)
            | CliprdrMessage::SendInitiateFileCopy(_) => {
                // File transfer via clipboard is not supported in VNC protocol.
                warn!("Clipboard file contents transfer is not supported, ignoring");
                Ok(None)
            }
            CliprdrMessage::Error(error) => {
                error!(error = %error, "Clipboard backend error (text-only)");

                // We can't do much here, as VNC clipboard protocol does not support error
                // reporting.
                Ok(None)
            }
        }
    }

    fn on_process_vnc(&mut self, event: Clipboard) -> anyhow::Result<Option<Clipboard>> {
        match event {
            Clipboard::Extended(_) => {
                warn!("Received extended clipboard message, but extended clipboard was not negotiated, skipping...");
            }
            Clipboard::Text(text) => {
                debug!("Received text clipboard message from remote, sending to client clipboard");

                let rdp_string = utf8_to_utf16_lossy(text.as_bytes(), true)?;
                self.pending_format_data_response = Some(FormatDataResponse::new_data(rdp_string));

                // Notify cliprdr backend about available data.
                self.cliprdr
                    .on_remote_copy(&[RdpClipboardFormat::new(RdpClipboardFormatId::CF_UNICODETEXT)]);
            }
        };

        Ok(None)
    }
}
