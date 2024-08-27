using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;

namespace Devolutions.IronVnc;

public class Framed<TS> where TS : Stream
{
    private readonly TS _stream;
    private List<byte> _buffer;
    private readonly Mutex _writeLock = new();

    public Framed(TS stream)
    {
        _stream = stream;
        _buffer = new List<byte>();
    }

    public (TS, List<byte>) GetInner()
    {
        return (_stream, _buffer);
    }

    public async Task<byte[]> ReadNextFrame(NextFrameInfo framed_info)
    {
        while (true)
        {
            var length = framed_info.FrameLength(Peek().ToArray());
            if (length.IsSome())
            {
                return await ReadExact(length.Unwrap());
            }
            else
            {
                var len = await Read();
                if (len == 0)
                {
                    throw new Exception("EOF");
                }
            }
        }
    }

    public async Task<byte[]?> ReadFrame(Func<byte[], OptionalUsize> findFrameLengthFn)
    {

        var decodeFrame = () =>
        {
            var optionalExpectedLength = findFrameLengthFn(Peek().ToArray());
            if (!optionalExpectedLength.IsSome()) return null;
            var expectedLength = (int)optionalExpectedLength.Unwrap();
            if (Peek().Length < expectedLength) return null;
            var frame = _buffer.Take(expectedLength).ToArray();
            _buffer = _buffer.Skip(expectedLength).ToList();
            return frame;
        };

        var frame = decodeFrame();

        if (frame != null)
        {
            return frame;
        }

        var len = await Read();

        if (len == 0)
        {
            var frameEof = decodeFrame();
            if (frameEof == null && Peek().Length == 0)
            {
                return null;
            }
            else if (frameEof == null)
            {
                throw new Exception("Unexpected EOF");
            }
            else
            {
                return frameEof;
            }
        }

        return null;
    }

    /// <summary>
    /// Returns a span that represents a portion of the underlying buffer without modifying it.
    /// </summary>
    /// <remarks>Memory safety: the Framed instance should not be modified (any read operations) while span is in use.</remarks>
    /// <returns>A span that represents a portion of the underlying buffer.</returns>
    public Span<byte> Peek()
    {
        return CollectionsMarshal.AsSpan(this._buffer);
    }

    /// <summary>
    /// Reads from 0 to size bytes from the front of the buffer, and remove them from the buffer keeping the rest.
    /// </summary>
    /// <param name="size">The number of bytes to read.</param>
    /// <returns>An array of bytes containing the read data.</returns>
    public async Task<byte[]> ReadExact(nuint size)
    {
        while (true)
        {
            if (_buffer.Count >= (int)size)
            {
                var res = this._buffer.Take((int)size).ToArray();
                this._buffer = this._buffer.Skip((int)size).ToList();
                return res;
            }

            var len = await this.Read();
            if (len == 0)
            {
                throw new Exception("EOF");
            }
        }
    }

    private async Task<int> Read()
    {
        var buffer = new byte[8096];
        Memory<byte> memory = buffer;
        var size = await this._stream.ReadAsync(memory);
        this._buffer.AddRange(buffer.Take(size));
        return size;
    }

    public async Task Write(byte[] data)
    {
        ReadOnlyMemory<byte> memory = data;
        await _stream.WriteAsync(memory);
    }

    public async Task Write(SliceU8 buf)
    {
        var toWrite = new byte[buf.Len()];
        buf.Fill(toWrite);
        await Write(toWrite);
    }
}
