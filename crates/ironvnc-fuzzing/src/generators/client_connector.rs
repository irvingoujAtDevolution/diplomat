use ironvnc_connector::client::ClientConnector;

#[derive(Arbitrary, Debug)]
pub struct Input<'a> {
    pub connector: ClientConnector,
    pub payload: &'a [u8],
}
