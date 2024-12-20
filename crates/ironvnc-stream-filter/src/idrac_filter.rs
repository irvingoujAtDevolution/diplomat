use std::collections::VecDeque;

use anyhow::Context;
use ironvnc_async::filter::StreamFilter;
use ironvnc_core::{PixelFormat, WriteBuf};
use ironvnc_idrac_impl::IDracPreset;
use ironvnc_idrac_pdu::client_messages::Key2;
use ironvnc_idrac_pdu::{AccessMode, IDRAC_MESSAGE_TYPE};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;
use ironvnc_session::{Extensions, MustPoll, ReadyToProcess, Session, SessionEvent};

pub struct IdracFilter {
    session: Session,
    ready_to_process: Option<ReadyToProcess>,
    event_queue: VecDeque<SessionEvent>,
}

impl IdracFilter {
    pub const INTEREST: u8 = IDRAC_MESSAGE_TYPE;

    pub fn new(vcsid2: Key2, request_shared_session: bool, sharing_approval_mode: AccessMode) -> Self {
        // iDRAC doesn't operate with FrameBuffers, so it's fine to go with some random values
        let (mut session, must_poll) = Session::builder(ServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
            pixel_format: PixelFormat::BPP32_COMMON,
            name: "iDRAC WebSocket stream filter".into(),
        })
        .with_preset(IDracPreset::new(vcsid2, request_shared_session, sharing_approval_mode))
        .build();

        let ready_to_process = Some(session.poll_end(must_poll));
        Self {
            session,
            ready_to_process,
            event_queue: VecDeque::new(),
        }
    }

    fn poll_session_events(
        session: &mut Session,
        must_poll: MustPoll,
        event_queue: &mut VecDeque<SessionEvent>,
    ) -> anyhow::Result<ReadyToProcess> {
        while let Some(event) = session.pop_event(&must_poll) {
            event_queue.push_back(event)
        }

        Ok(session.poll_end(must_poll))
    }
}

impl StreamFilter for IdracFilter {
    fn filter(&mut self, src: &[u8], out: &mut WriteBuf) -> std::io::Result<()> {
        let pdu_len = self.find_length(src)?;

        if let Some(length) = pdu_len {
            trace!(length, "Frame received");

            let frame = &src[..length];

            let Some(ready_to_process) = self.ready_to_process.take() else {
                return Ok(());
            };

            let must_poll = self
                .session
                .process_frame(frame, out, ready_to_process)
                .context("process frame")
                .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err.to_string()))?;

            let ready_to_process =
                IdracFilter::poll_session_events(&mut self.session, must_poll, &mut self.event_queue)
                    .context("handle session events")
                    .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidData, err.to_string()))?;

            self.ready_to_process = Some(ready_to_process);
        };

        Ok(())
    }

    fn find_length(&self, bytes: &[u8]) -> std::io::Result<Option<usize>> {
        if let Some(ready_to_process) = &self.ready_to_process {
            Ok(self.session.find_frame_length(bytes, ready_to_process)?)
        } else {
            Ok(None)
        }
    }

    fn take_events(&mut self) -> VecDeque<SessionEvent> {
        core::mem::take(&mut self.event_queue)
    }

    fn take_extensions(&mut self) -> Extensions {
        core::mem::take(&mut self.session.ctx.extensions)
    }

    fn interest(&self) -> u8 {
        IdracFilter::INTEREST
    }
}
