use iron_remote_desktop::{IronErrorKind, RDCleanPathDetails};
use ironvnc::connector::{ConnectorError, ConnectorErrorKind};

pub(crate) struct IronError {
    kind: IronErrorKind,
    source: anyhow::Error,
}

impl IronError {
    pub(crate) fn with_kind(mut self, kind: IronErrorKind) -> Self {
        self.kind = kind;
        self
    }
}

impl iron_remote_desktop::IronError for IronError {
    fn backtrace(&self) -> String {
        format!("{:?}", self.source)
    }

    fn kind(&self) -> IronErrorKind {
        self.kind
    }

    fn rdcleanpath_details(&self) -> Option<RDCleanPathDetails> {
        None
    }
}

impl From<anyhow::Error> for IronError {
    fn from(e: anyhow::Error) -> Self {
        Self {
            kind: IronErrorKind::General,
            source: e,
        }
    }
}

impl From<ConnectorError> for IronError {
    fn from(value: ConnectorError) -> Self {
        let kind = match value.kind() {
            ConnectorErrorKind::Payload(_) => IronErrorKind::General,
            ConnectorErrorKind::Reason(_) => IronErrorKind::General,
            ConnectorErrorKind::BadCredentials => IronErrorKind::General,
            ConnectorErrorKind::LogonFailure(_) => IronErrorKind::LogonFailure,
            ConnectorErrorKind::WrongPassword(_) => IronErrorKind::WrongPassword,
            ConnectorErrorKind::General => IronErrorKind::General,
        };

        Self {
            kind,
            source: anyhow::Error::new(value),
        }
    }
}
