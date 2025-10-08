#[cfg(feature = "cliprdr-proxy")]
mod proxy;
#[cfg(all(windows, feature = "cliprdr-proxy"))]
mod win_clipboard;

pub mod format;

#[cfg(feature = "cliprdr-proxy")]
pub use ironrdp_cliprdr::backend::{ClipboardMessage as CliprdrMessage, ClipboardMessageProxy as CliprdrMessageSender};
// This crate is used only on Windows platform with `cliprdr-proxy` feature enabled.
#[cfg(windows)]
use ironrdp_cliprdr_native as _;
#[cfg(feature = "cliprdr-proxy")]
pub use proxy::{ClientClipboardMessageSender, CliprdrProxy, CliprdrProxyRx, CliprdrProxyTx, cliprdr_proxy_channel};
#[cfg(all(windows, feature = "cliprdr-proxy"))]
pub use win_clipboard::{WinClipboard, WinClipboardGuard};

pub(crate) fn utf16_to_utf8_lossy(mut data: &[u8], null_terminated: bool) -> anyhow::Result<Vec<u8>> {
    if !data.len().is_multiple_of(2) {
        anyhow::bail!("invalid UTF16 string length");
    }

    // Trim null character.
    if data.len() >= 2 && data[data.len() - 1] == 0 && data[data.len() - 2] == 0 {
        data = &data[..data.len() - 2];
    }

    let utf16_buffer = data
        .chunks(2)
        .map(|chunk| u16::from_le_bytes([chunk[0], chunk[1]]))
        .collect::<Vec<_>>();

    let mut utf8 = String::from_utf16_lossy(&utf16_buffer).into_bytes();

    if null_terminated {
        utf8.push(0);
    }

    Ok(utf8)
}

pub(crate) fn utf8_to_utf16_lossy(mut data: &[u8], null_terminated: bool) -> anyhow::Result<Vec<u8>> {
    // Trim null character.
    if data.last() == Some(&0) {
        data = &data[..data.len() - 1];
    }

    let mut utf16 = String::from_utf8_lossy(data)
        .encode_utf16()
        .flat_map(|utf16| {
            let bytes = utf16.to_le_bytes();
            [bytes[0], bytes[1]]
        })
        .collect::<Vec<u8>>();

    if null_terminated {
        utf16.push(0);
        utf16.push(0);
    }

    Ok(utf16)
}
