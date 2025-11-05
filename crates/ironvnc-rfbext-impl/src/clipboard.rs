use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context as _, bail};
use ironvnc_clipboard_types::Clipboard;
use ironvnc_core::{Decode as _, Encode as _, FindLength as _, IntoOwned as _, TypeTag as _, VncStr, WriteBuf};
use ironvnc_rfbext_pdu::client::ClientCutTextExtended;
use ironvnc_rfbext_pdu::clipboard::{ActionsFlags, ClipboardFormat, ExtendedClipboard, FormatsFlags, RfbExtClipboard};
use ironvnc_rfbext_pdu::server::ServerCutTextExtended;
use ironvnc_rfc6143_pdu::clipboard::Rfc6143Clipboard;
use ironvnc_session::{MessageHandler, SessionAction, SessionCtx, SessionEvent, SessionResult};

struct ExtendedClipboardNegotiated;

pub struct ServerCutTextHandler;

impl MessageHandler for ServerCutTextHandler {
    fn interest(&self) -> u8 {
        ServerCutTextExtended::MESSAGE_TYPE
    }

    fn find_frame_length(&self, _: &SessionCtx, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
        ServerCutTextExtended::find_frame_length(bytes)
    }

    fn handle(&mut self, ctx: &mut SessionCtx, frame: &[u8], _: &mut WriteBuf) -> SessionResult<()> {
        let server_cut_text = ServerCutTextExtended::decode(frame)?.into_owned();

        let map_clipboard_format = |value: ClipboardFormat| -> Option<ironvnc_clipboard_types::ClipboardFormat> {
            match value {
                ClipboardFormat::TEXT => Some(ironvnc_clipboard_types::ClipboardFormat::Text),
                ClipboardFormat::RTF => Some(ironvnc_clipboard_types::ClipboardFormat::RTF),
                ClipboardFormat::HTML => Some(ironvnc_clipboard_types::ClipboardFormat::HTML),
                ClipboardFormat::DIB => Some(ironvnc_clipboard_types::ClipboardFormat::DIB),
                ClipboardFormat::FILES => Some(ironvnc_clipboard_types::ClipboardFormat::FILES),
                _ => None,
            }
        };

        let map_action = |action: ActionsFlags| -> Option<ironvnc_clipboard_types::Action> {
            match action {
                ActionsFlags::CAPS => Some(ironvnc_clipboard_types::Action::Capabilities),
                ActionsFlags::REQUEST => Some(ironvnc_clipboard_types::Action::Request),
                ActionsFlags::PEEK => Some(ironvnc_clipboard_types::Action::Peek),
                ActionsFlags::NOTIFY => Some(ironvnc_clipboard_types::Action::Notify),
                ActionsFlags::PROVIDE => Some(ironvnc_clipboard_types::Action::Provide),
                _ => None,
            }
        };

        let map_format = |format: FormatsFlags| -> Option<ironvnc_clipboard_types::ClipboardFormat> {
            match format {
                FormatsFlags::TEXT => Some(ironvnc_clipboard_types::ClipboardFormat::Text),
                FormatsFlags::RTF => Some(ironvnc_clipboard_types::ClipboardFormat::RTF),
                FormatsFlags::HTML => Some(ironvnc_clipboard_types::ClipboardFormat::HTML),
                FormatsFlags::DIB => Some(ironvnc_clipboard_types::ClipboardFormat::DIB),
                _ => None,
            }
        };

        let map_formats =
            |formats: FormatsFlags| -> anyhow::Result<BTreeSet<ironvnc_clipboard_types::ClipboardFormat>> {
                let mut mapped = BTreeSet::new();
                for format in formats.iter() {
                    mapped.insert(
                        map_format(format).with_context(|| format!("server sent unknown format value: {format:?}"))?,
                    );
                }

                Ok(mapped)
            };

        let clipboard =
            match server_cut_text.clipboard {
                RfbExtClipboard::Rfc6143(rfc6143) => Clipboard::new_text(
                    String::from_utf8(rfc6143.text.as_bytes().to_owned()).context("server sent non UTF-8 clipboard")?,
                ),
                RfbExtClipboard::Extended(extended) => match extended {
                    ExtendedClipboard::Capabilities { formats, actions } => {
                        ctx.extensions.insert(ExtendedClipboardNegotiated);

                        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Capabilities {
                            formats: {
                                let mut mapped = BTreeMap::new();
                                for (format, max_size) in formats {
                                    mapped.insert(
                                        map_clipboard_format(format).with_context(|| {
                                            format!("server sent unknown capability format: {format:?}")
                                        })?,
                                        max_size,
                                    );
                                }
                                mapped
                            },
                            actions: {
                                let mut mapped = BTreeSet::new();
                                for action in actions.iter() {
                                    mapped.insert(map_action(action).with_context(|| {
                                        format!("server sent unknown capability action: {action:?}")
                                    })?);
                                }
                                mapped
                            },
                        })
                    }
                    ExtendedClipboard::Request { formats } => {
                        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Request {
                            formats: map_formats(formats)?,
                        })
                    }
                    ExtendedClipboard::Peek => Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Peek),
                    ExtendedClipboard::Notify { formats } => {
                        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Notify {
                            formats: map_formats(formats)?,
                        })
                    }
                    ExtendedClipboard::Provide { data, formats } => {
                        Clipboard::Extended(ironvnc_clipboard_types::ExtendedClipboard::Provide {
                            formats: map_formats(formats)?,
                            data: data.as_bytes().to_vec(),
                        })
                    }
                },
            };

        ctx.event_queue.enqueue(SessionEvent::Clipboard(clipboard));

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutTextActionExtended {
    pub clipboard: Clipboard,
}

impl SessionAction for CutTextActionExtended {}

pub fn on_cut_text_extended(
    CutTextActionExtended { clipboard }: CutTextActionExtended,
    ctx: &mut SessionCtx,
    out: &mut WriteBuf,
) -> SessionResult<()> {
    let map_clipboard_format = |value: ironvnc_clipboard_types::ClipboardFormat| -> ClipboardFormat {
        match value {
            ironvnc_clipboard_types::ClipboardFormat::Text => ClipboardFormat::TEXT,
            ironvnc_clipboard_types::ClipboardFormat::RTF => ClipboardFormat::RTF,
            ironvnc_clipboard_types::ClipboardFormat::HTML => ClipboardFormat::HTML,
            ironvnc_clipboard_types::ClipboardFormat::DIB => ClipboardFormat::DIB,
            ironvnc_clipboard_types::ClipboardFormat::FILES => ClipboardFormat::FILES,
        }
    };

    let map_action = |action: ironvnc_clipboard_types::Action| -> ActionsFlags {
        match action {
            ironvnc_clipboard_types::Action::Capabilities => ActionsFlags::CAPS,
            ironvnc_clipboard_types::Action::Request => ActionsFlags::REQUEST,
            ironvnc_clipboard_types::Action::Peek => ActionsFlags::PEEK,
            ironvnc_clipboard_types::Action::Notify => ActionsFlags::NOTIFY,
            ironvnc_clipboard_types::Action::Provide => ActionsFlags::PROVIDE,
        }
    };

    let map_format = |format: ironvnc_clipboard_types::ClipboardFormat| -> FormatsFlags {
        match format {
            ironvnc_clipboard_types::ClipboardFormat::Text => FormatsFlags::TEXT,
            ironvnc_clipboard_types::ClipboardFormat::RTF => FormatsFlags::RTF,
            ironvnc_clipboard_types::ClipboardFormat::HTML => FormatsFlags::HTML,
            ironvnc_clipboard_types::ClipboardFormat::DIB => FormatsFlags::DIB,
            ironvnc_clipboard_types::ClipboardFormat::FILES => FormatsFlags::FILES,
        }
    };

    let map_formats = |formats: &BTreeSet<ironvnc_clipboard_types::ClipboardFormat>| -> FormatsFlags {
        formats
            .iter()
            .copied()
            .map(map_format)
            .fold(FormatsFlags::empty(), |acc, value| acc | value)
    };

    let clipboard = match clipboard {
        Clipboard::Text(text) => RfbExtClipboard::Rfc6143(Rfc6143Clipboard {
            text: VncStr::from(text),
        }),
        Clipboard::Extended(extended) => {
            if ctx.extensions.get::<ExtendedClipboardNegotiated>().is_none() {
                bail!("Extended clipboard is not negotiated");
            }

            match extended {
                ironvnc_clipboard_types::ExtendedClipboard::Capabilities { formats, actions } => {
                    RfbExtClipboard::Extended(ExtendedClipboard::Capabilities {
                        formats: {
                            let mut mapped = BTreeMap::new();
                            for (format, max_size) in formats {
                                mapped.insert(map_clipboard_format(format), max_size);
                            }
                            mapped
                        },
                        actions: actions
                            .iter()
                            .copied()
                            .map(map_action)
                            .fold(ActionsFlags::empty(), |acc, value| acc | value),
                    })
                }
                ironvnc_clipboard_types::ExtendedClipboard::Request { formats } => {
                    RfbExtClipboard::Extended(ExtendedClipboard::Request {
                        formats: map_formats(&formats),
                    })
                }
                ironvnc_clipboard_types::ExtendedClipboard::Peek => RfbExtClipboard::Extended(ExtendedClipboard::Peek),
                ironvnc_clipboard_types::ExtendedClipboard::Notify { formats } => {
                    RfbExtClipboard::Extended(ExtendedClipboard::Notify {
                        formats: map_formats(&formats),
                    })
                }
                ironvnc_clipboard_types::ExtendedClipboard::Provide { data, formats } => {
                    RfbExtClipboard::Extended(ExtendedClipboard::Provide {
                        formats: map_formats(&formats),
                        data: data.into(),
                    })
                }
            }
        }
    };

    ClientCutTextExtended { clipboard }.encode_buf(out)?;

    Ok(())
}
