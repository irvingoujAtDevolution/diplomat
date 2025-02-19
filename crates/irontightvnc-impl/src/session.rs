use irontightvnc_pdu::OwnedTightServerInit;
use ironvnc_session::{Session, SessionPreset, SessionResult};

pub struct TightPreset(pub OwnedTightServerInit);

impl SessionPreset for TightPreset {
    fn apply(&mut self, _session: &mut Session) -> SessionResult<()> {
        Ok(())
    }
}
