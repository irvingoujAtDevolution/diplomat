use ironvnc_session::SessionAction;

#[derive(Clone)]
pub enum ChatAction {
    Message(String),
    Open,
    Close,
}

impl SessionAction for ChatAction {}
