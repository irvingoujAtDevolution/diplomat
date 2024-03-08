use ironultravnc_pdu::file_transfer::UltraFileTransfer;
use ironvnc_core::WriteBuf;
use ironvnc_session::{make_message_handler, Session, SessionCtx, SessionPreset, SessionResult};

use crate::{FileTransferCtx, StorageFactory, TransferStatus};

pub struct UltraPreset {
    storage_factory: Option<StorageFactory>,
}

impl UltraPreset {
    pub fn new(storage_factory: StorageFactory) -> Self {
        Self {
            storage_factory: Some(storage_factory),
        }
    }
}

impl SessionPreset for UltraPreset {
    fn apply(&mut self, session: &mut Session) {
        let storage_factory = self
            .storage_factory
            .take()
            .expect("SessionPreset::apply is expected to be called only once");

        session.ctx.extensions.insert(FileTransferCtx {
            status: TransferStatus::SessionIdle,
            storage_factory,
            file_transfer_available: None,
            directory_contents_reception: false,
        });

        session.register_message_handler(make_message_handler(on_file_transfer_message));
    }
}

fn on_file_transfer_message(message: UltraFileTransfer, ctx: &mut SessionCtx, _: &mut WriteBuf) -> SessionResult<()> {
    let file_transfer_ctx = ctx
        .extensions
        .get_mut::<FileTransferCtx>()
        .expect("FileTransferCtx must be present upon receiving UltraFileTransfer message");

    match message {
        UltraFileTransfer::SessionStart => {
            file_transfer_ctx.status = TransferStatus::SessionOpen;
            debug!("Opened a file transfer session");
        }
        UltraFileTransfer::SessionEnd => {
            warn!("Server sent SessionClosed message which is only expected to be sent by the client side");
        }
    }

    Ok(())
}
