namespace Devolutions.IronVnc;

public enum ClientConnectorStateEnum : int
{
    Failed = 0,
    ExchangeVersion = 1,
    ExchangeSecurity = 2,
    SecurityHandshake = 3,
    TransportUpgrade = 4,
    WaitForSecurityResult = 5,
    WaitForServerInit = 6,
    Connected = 7,
    SendPreconnectionBlob = 8,
    PostServerInit = 9,
}