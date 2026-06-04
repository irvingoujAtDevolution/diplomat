using System;
using System.IO;
using System.Threading;
using System.Threading.Tasks;

namespace Devolutions.IronVnc.ReplayBench;

/// <summary>
/// Read-only stream over recorded server->client wire bytes (mirrors Rust's ReplayTraffic).
/// Streams the capture from an underlying file-backed <see cref="Stream"/> (e.g. a
/// <see cref="FileStream"/>) rather than buffering the whole recording in memory — a multi-GB
/// capture would otherwise blow the ~2 GB managed-array limit of <c>File.ReadAllBytes</c>. Reads
/// pull the captured bytes sequentially and advance; writes (the client's handshake/protocol
/// replies) are discarded, exactly like the Rust ReplayTraffic write-sink.
/// </summary>
public sealed class ReplayStream : Stream
{
    private readonly Stream _inner;
    private readonly long _length;
    private readonly bool _ownsInner;
    private long _position;

    /// <param name="inner">The file-backed source of recorded bytes. Read sequentially from its
    /// current position; must be readable and report a valid <see cref="Stream.Length"/>.</param>
    /// <param name="ownsInner">When true, disposing this stream disposes <paramref name="inner"/>.</param>
    public ReplayStream(Stream inner, bool ownsInner = true)
    {
        _inner = inner ?? throw new ArgumentNullException(nameof(inner));
        if (!_inner.CanRead)
        {
            throw new ArgumentException("inner stream must be readable", nameof(inner));
        }

        _length = _inner.Length;
        _ownsInner = ownsInner;
        // Anchor to the inner stream's actual position so AtEof/progress are correct even if the
        // caller hands us a stream that is not at offset 0 (Replayer always passes a fresh one).
        _position = _inner.CanSeek ? _inner.Position : 0;
    }

    /// <summary>True once every captured byte has been read out.</summary>
    public bool AtEof => _position >= _length;

    public override bool CanRead => true;
    public override bool CanWrite => true; // writes accepted but discarded
    public override bool CanSeek => false;

    public override int Read(byte[] buffer, int offset, int count)
    {
        var read = _inner.Read(buffer, offset, count);
        _position += read;
        return read;
    }

    public override int Read(Span<byte> buffer)
    {
        var read = _inner.Read(buffer);
        _position += read;
        return read;
    }

    public override Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken cancellationToken)
        => ReadAsync(buffer.AsMemory(offset, count), cancellationToken).AsTask();

    public override async ValueTask<int> ReadAsync(Memory<byte> buffer, CancellationToken cancellationToken = default)
    {
        var read = await _inner.ReadAsync(buffer, cancellationToken).ConfigureAwait(false);
        _position += read;
        return read;
    }

    // Writes are the client's replies during replay: discard them.
    public override void Write(byte[] buffer, int offset, int count)
    {
        // no-op
    }

    public override Task WriteAsync(byte[] buffer, int offset, int count, CancellationToken cancellationToken)
    {
        return Task.CompletedTask;
    }

    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer, CancellationToken cancellationToken = default)
    {
        return ValueTask.CompletedTask;
    }

    public override void Flush()
    {
        // no-op
    }

    public override long Length => _length;

    public override long Position
    {
        get => _position;
        set => throw new NotSupportedException("ReplayStream is not seekable.");
    }

    public override long Seek(long offset, SeekOrigin origin)
        => throw new NotSupportedException("ReplayStream is not seekable.");

    public override void SetLength(long value)
        => throw new NotSupportedException("ReplayStream is read-only.");

    protected override void Dispose(bool disposing)
    {
        if (disposing && _ownsInner)
        {
            _inner.Dispose();
        }

        base.Dispose(disposing);
    }
}
