using System.Net.Sockets;
using Microsoft.CodeAnalysis.CSharp.Syntax;

namespace Devolutions.IronVnc.Example;


class IronVnc
{


    private string username;
    private string password;
    private string host;
    private int port = 5901;
    private Session? session;

    private Framed<NetworkStream>? framed;

    public event EventHandler? resizeEvent;
    public event EventHandler? resolutionChangeEvent;
    public event EventHandler<ImgRegion>? repaintEvent;


    private event EventHandler<(int, int)>? windowSizeChange;
    public void OnWindowResize(
        int width,
        int height
    )
    {
        windowSizeChange?.Invoke(this, (width, height));
    }

    public IronVnc(ConfigManager config)
    {
        Log.InitWithEnv();
        var username = config.username;
        var password = config.password;
        var host = config.host;

        if (username == null || password == null || host == null)
        {
            throw new Exception($"missing params: username: {username}, password: {password}, host: {host}");
        }

        this.username = config.username!;
        this.password = config.password!;
        this.host = config.host!;

    }

    public async Task<ConnectResult> Connect()
    {
        var tcpStream = new TcpClient(host, port).GetStream();
        framed = new Framed<NetworkStream>(tcpStream);
        var authIdentity = GenericAuthIdentity.NewWithOsRand(username, password);
        var connector = ClientConnector.New(authIdentity, SecuritySelector.NewIronSecuritySelector());
        var writeBuf = WriteBuf.New();

        while (true)
        {
            writeBuf.Clear();
            nuint responseLen;
            var nextFrameInfo = connector.NextFrameInfo();
            if (nextFrameInfo != null)
            {
                var bytes = await framed.ReadNextFrame(nextFrameInfo);
                responseLen = connector.Step(bytes, writeBuf);
            }
            else
            {
                responseLen = connector.StepNoInput(writeBuf);
            }
            Console.WriteLine($"Response length: {responseLen}");
            var responseSlice = writeBuf.Filled();
            await framed.Write(responseSlice);

            var connectorState = connector.GetState();
            var stateType = connectorState.GetEnumType();
            if (stateType == ClientConnectorStateEnum.ExchangeSecurity)
            {

                Console.WriteLine("ExchangeSecurity");
            }
            else if (stateType == ClientConnectorStateEnum.TransportUpgrade)
            {
                Console.WriteLine("TransportUpgrade Needed");
                return ConnectResult.TransportUpgrade();
            }
            else if (stateType == ClientConnectorStateEnum.Connected)
            {
                Console.WriteLine("Connected");
                var connectedResult = connectorState.GetConnected();
                return ConnectResult.Connected(connectedResult);
            }
            else
            {
                Console.WriteLine($"Unknown state {stateType}");
                continue;
            }

        }
    }

    public void StartActiveSession(
        ReadyToProcess readyToProcess
    )
    {
        var serverTaskProcess = async () =>
        {

            Console.WriteLine("Active session");
            while (true)
            {

                var outBuffer = WriteBuf.New();
                MustPoll? mustPoll = null;
                var ioLoopFlag = true;
                while (ioLoopFlag)
                {
                    Console.WriteLine("Waiting for frame");
                    var frame = await framed!.ReadFrame(session!, readyToProcess);
                    if (frame == null)
                    {
                        Console.WriteLine("read frame null");
                        continue;
                    }
                    Console.WriteLine($"frame: {frame.Length}");
                    mustPoll = session!.ProcessFrame(frame, outBuffer, readyToProcess);
                    break;
                }

                var result = pollSessionEvent(mustPoll!, outBuffer);
                await framed!.Write(outBuffer.Filled());

                if (!result.terminated)
                {
                    Console.WriteLine("Continue Active Session");
                    readyToProcess = result.readyToProcess!;
                    continue;
                }
                else
                {
                    break;
                }
            }
        };
        _ = Task.Run(async () => await serverTaskProcess()).ContinueWith(t =>
        {
            if (t.IsFaulted)
            {
                Console.WriteLine(t.Exception);
            }
            else
            {
                Console.WriteLine("task is finished with no error");
            }
        });
    }


    public async Task<PollSessionEventResult> IgniteSession(
        ClientConnectorStateConnected connected,
        ushort width,
        ushort height
    )
    {
        Console.WriteLine("Ignite session");
        var serverInit = connected.GetServerInit();
        var builder = SessionBuilder.New(serverInit);
        builder.WithDefaultEncoding();
        builder.WithPreset(Preset.RFC6143);
        builder.WithPreset(Preset.Rfbext);
        builder.WithDefaultEncodingFilter();
        builder.WithDesktopSize(width, height);

        var buildResult = builder.Build();
        var mustPoll = buildResult.GetMustPoll();
        session = buildResult.GetSession();

        var writeBuf = WriteBuf.New();

        var result = pollSessionEvent(mustPoll, writeBuf);

        await framed!.Write(writeBuf.Filled());
        Console.WriteLine("Ignite session done");
        return result;
    }

    private PollSessionEventResult pollSessionEvent(
        MustPoll mustPoll,
        WriteBuf writeBuf
        )
    {
        Console.WriteLine("Poll session event");
        while (true)
        {
            var sessionEvent = session!.PopEvent(mustPoll);
            if (sessionEvent == null)
            {
                Console.WriteLine("sessionEvent is null");
                break;
            }
            var type = sessionEvent.GetEnumType();
            Console.WriteLine($"sessionEvent: {sessionEvent.GetEnumType()}");

            if (type == SessionEventEnum.FramebufferUpdated)
            {
                var frameBufferUpdated = sessionEvent.GetFramebufferUpdated();
                var frameBuffer = session.GetCtx().GetFrameBuffer();
                var img = frameBuffer.ToOwnedSubImage(
                    frameBufferUpdated.GetLeft(),
                    frameBufferUpdated.GetTop(),
                    frameBufferUpdated.GetWidth(),
                    frameBufferUpdated.GetHeight()
                );

                var imgRegion = ImgRegion.New(
                    frameBufferUpdated.GetLeft(),
                    frameBufferUpdated.GetTop(),
                    img
                );

                repaintEvent?.Invoke(this, imgRegion);
            }
            else if (type == SessionEventEnum.Callback)
            {
                var callback = sessionEvent.GetCallback();
                callback.Call(session, writeBuf);
            }
            else if (type == SessionEventEnum.Terminate)
            {
                Console.WriteLine("Terminate");

                return new PollSessionEventResult
                {
                    terminated = true
                };
            }
            else
            {
                Console.WriteLine($"don't want to handle type {type}");
            }

        }


        var readyToProcess = session.PollEnd(mustPoll); ;
        return new PollSessionEventResult
        {
            readyToProcess = readyToProcess
        };
    }

    public class PollSessionEventResult
    {
        public bool terminated = false;
        public ReadyToProcess? readyToProcess;
    }
}

public enum ConnectResultType
{
    Connected,
    TransportUpgrade,
    Failed
}



public class ConnectResult
{
    public ConnectResultType connectionResultType { get; private set; }
    public ClientConnectorStateConnected? connected { get; private set; }

    public static ConnectResult Connected(ClientConnectorStateConnected connected)
    {
        return new ConnectResult()
        {
            connectionResultType = ConnectResultType.Connected,
            connected = connected
        };
    }

    public static ConnectResult TransportUpgrade()
    {
        return new ConnectResult()
        {
            connectionResultType = ConnectResultType.TransportUpgrade
        };
    }

    public static ConnectResult Failed()
    {
        return new ConnectResult()
        {
            connectionResultType = ConnectResultType.Failed
        };
    }
}