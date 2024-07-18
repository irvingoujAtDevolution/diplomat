use std::collections::BTreeMap;

use ironvnc_rfbext_pdu::client::{ClientCutTextExtended, OwnedClientCutTextExtended};
use ironvnc_rfbext_pdu::clipboard::{ActionsFlags, ClipboardFormat, ExtendedClipboard, FormatsFlags, RfbExtClipboard};
use ironvnc_rfbext_pdu::server::{OwnedServerCutTextExtended, ServerCutTextExtended};
use ironvnc_rfc6143_pdu::client::{ClientCutText, OwnedClientCutText};
use ironvnc_rfc6143_pdu::clipboard::Rfc6143Clipboard;
use ironvnc_rfc6143_pdu::server::{OwnedServerCutText, ServerCutText};
use proptest::bits;
use proptest::collection::{btree_map, vec};
use proptest::prelude::*;

use crate::rfb::vnc_string;

pub fn client_cut_text() -> impl Strategy<Value = OwnedClientCutText> {
    vnc_string().prop_map(|text| ClientCutText {
        clipboard: Rfc6143Clipboard { text },
    })
}

pub fn client_cut_text_extended() -> impl Strategy<Value = OwnedClientCutTextExtended> {
    prop_oneof![
        vnc_string().prop_map(|text| ClientCutTextExtended {
            clipboard: RfbExtClipboard::Rfc6143(Rfc6143Clipboard { text }),
        }),
        extended_clipboard().prop_map(|extended| ClientCutTextExtended {
            clipboard: RfbExtClipboard::Extended(extended),
        })
    ]
}

pub fn server_cut_text() -> impl Strategy<Value = OwnedServerCutText> {
    vnc_string().prop_map(|text| ServerCutText {
        clipboard: Rfc6143Clipboard { text },
    })
}

pub fn server_cut_text_extended() -> impl Strategy<Value = OwnedServerCutTextExtended> {
    prop_oneof![
        vnc_string().prop_map(|text| ServerCutTextExtended {
            clipboard: RfbExtClipboard::Rfc6143(Rfc6143Clipboard { text }),
        }),
        extended_clipboard().prop_map(|extended| ServerCutTextExtended {
            clipboard: RfbExtClipboard::Extended(extended),
        })
    ]
}

fn extended_clipboard() -> impl Strategy<Value = ExtendedClipboard<'static>> {
    prop_oneof![
        extended_clipboard_capabilities(),
        extended_clipboard_request(),
        Just(ExtendedClipboard::Peek),
        extended_clipboard_notify(),
        extended_clipboard_provide(),
    ]
}

prop_compose! {
    fn extended_clipboard_capabilities()
        (
            formats_count in 1..3usize,
            actions_count in 1..3usize,
        )
        (
            formats in extended_clipboard_capabilities_formats(formats_count),
            mut actions in  extended_clipboard_actions(actions_count),
        ) -> ExtendedClipboard<'static> {
            actions.insert(ActionsFlags::CAPS);

            ExtendedClipboard::Capabilities {
                formats,
                actions,
            }
        }
}

prop_compose! {
    fn extended_clipboard_request()
        (
            formats_count in 1..3usize,
        )
        (
            formats in extended_clipboard_formats(formats_count),
        ) -> ExtendedClipboard<'static> {
            ExtendedClipboard::Request {
                formats,
            }
        }
}

prop_compose! {
    fn extended_clipboard_notify()
        (
            formats_count in 1..3usize,
        )
        (
            formats in extended_clipboard_formats(formats_count),
        ) -> ExtendedClipboard<'static> {
            ExtendedClipboard::Notify {
                formats,
            }
        }
}

prop_compose! {
    fn extended_clipboard_provide()
        (
            data_length in 0..32usize,
            formats_count in 1..3usize,
        )
        (
            formats in extended_clipboard_formats(formats_count),
            data in vec(prop::num::u8::ANY, data_length),
        ) -> ExtendedClipboard<'static> {
            ExtendedClipboard::Provide {
                data: data.into(),
                formats,
            }
        }
}

fn extended_clipboard_formats(count: usize) -> impl Strategy<Value = FormatsFlags> {
    bits::u16::sampled(count, 0..16)
        .prop_map(FormatsFlags::from_bits_retain)
        .no_shrink()
}

fn extended_clipboard_capabilities_formats(count: usize) -> impl Strategy<Value = BTreeMap<ClipboardFormat, u32>> {
    btree_map(
        extended_clipboard_formats(1).prop_map(|format| {
            ClipboardFormat::new(format.bits())
                .expect("extended_clipboard_formats returns a perfect format value. We mustn't panic.")
        }),
        prop::num::u32::ANY,
        count,
    )
    .no_shrink()
    .boxed()
}

fn extended_clipboard_actions(count: usize) -> impl Strategy<Value = ActionsFlags> {
    bits::u16::sampled(count, 8..13) // from ActionsFlags::CAPS to ActionsFlags::PROVIDE
        .prop_map(ActionsFlags::from_bits_retain)
        .no_shrink()
}
