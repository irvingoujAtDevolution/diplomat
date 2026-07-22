use std::collections::VecDeque;

use anyhow::Context as _;
use ironvnc_async::filter::StreamFilter;
use ironvnc_core::{PixelFormat, WriteBuf};
use ironvnc_idrac_impl::IDracPreset;
use ironvnc_idrac_pdu::client_messages::Key2;
use ironvnc_idrac_pdu::{AccessMode, IDRAC_MESSAGE_TYPE};
use ironvnc_rfc6143_pdu::initialisation::Rfc6143ServerInit;
use ironvnc_session::{MustPoll, PixelLayout, ReadyToProcess, Session, SessionBuilder, SessionEvent};
use tracing::trace;

pub struct IdracFilter {
    session: Session,
    ready_to_process: Option<ReadyToProcess>,
    event_queue: VecDeque<SessionEvent>,
}

impl IdracFilter {
    pub const INTEREST: u8 = IDRAC_MESSAGE_TYPE;

    pub fn new(vcsid2: Key2, request_shared_session: bool, sharing_approval_mode: AccessMode) -> Self {
        // iDRAC doesn't operate with FrameBuffers, so it's fine to go with some random values
        #[expect(
            clippy::missing_panics_doc,
            reason = "SessionBuilder::build doesn't fail with valid parameters"
        )]
        // Dummy session for stream filtering; its framebuffer is never rendered, so the layout is arbitrary.
        let (mut session, must_poll) = Session::builder(
            Box::new(Rfc6143ServerInit {
                framebuffer_width: 1,
                framebuffer_height: 1,
                pixel_format: PixelFormat::RGB888LE,
                name: "iDRAC WebSocket stream filter".into(),
            }),
            PixelLayout::Rgba,
        )
        .with_preset(IDracPreset::new(vcsid2, request_shared_session, sharing_approval_mode))
        .build()
        .expect("SessionBuilder::build shouldn't fail with valid parameters");

        let ready_to_process = Some(session.poll_end(must_poll));
        Self {
            session,
            ready_to_process,
            event_queue: VecDeque::new(),
        }
    }

    fn take_events(&mut self) -> VecDeque<SessionEvent> {
        core::mem::take(&mut self.event_queue)
    }

    fn poll_session_events(
        session: &mut Session,
        must_poll: MustPoll,
        event_queue: &mut VecDeque<SessionEvent>,
    ) -> ReadyToProcess {
        while let Some(event) = session.pop_event(&must_poll) {
            event_queue.push_back(event)
        }

        session.poll_end(must_poll)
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
                .map_err(|err| {
                    #[expect(
                        clippy::std_instead_of_core,
                        reason = "`io` module as part \
                    of `core` is still in nightly (see https://github.com/rust-lang/rust/issues/154046),\
                     but clippy falsely complains about it"
                    )]
                    {
                        std::io::Error::new(std::io::ErrorKind::InvalidData, err.to_string())
                    }
                })?;

            let ready_to_process =
                IdracFilter::poll_session_events(&mut self.session, must_poll, &mut self.event_queue);

            self.ready_to_process = Some(ready_to_process);
        };

        Ok(())
    }

    fn find_length(&self, bytes: &[u8]) -> std::io::Result<Option<usize>> {
        if let Some(ready_to_process) = &self.ready_to_process {
            return Ok(self.session.find_frame_length(bytes, ready_to_process)?);
        }

        Ok(None)
    }

    fn take_virtual_session(&mut self) -> Session {
        let mut session = core::mem::replace(
            &mut self.session,
            SessionBuilder::new(
                Box::new(Rfc6143ServerInit {
                    framebuffer_width: 1,
                    framebuffer_height: 1,
                    pixel_format: PixelFormat::RGB888LE,
                    name: "".into(),
                }),
                PixelLayout::Rgba,
            )
            .build()
            .expect("SessionBuilder::build shouldn't fail with valid parameters")
            .0,
        );
        session.ctx_mut().event_queue.extend(self.take_events());

        session
    }

    fn interest(&self) -> u8 {
        IdracFilter::INTEREST
    }
}
