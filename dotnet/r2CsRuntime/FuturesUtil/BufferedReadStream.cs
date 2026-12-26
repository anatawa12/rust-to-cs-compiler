using System.IO;

namespace r2CsRuntime;

// Read-only buffering stream for BufReader. Seeking drops the buffered bytes.
internal sealed class BufferedReadStream : Stream
{
    private const int BufferSize = 8 * 1024;
    private readonly Stream _inner;
    private readonly byte[] _buffer = new byte[BufferSize];
    private int _pos;
    private int _len;

    public BufferedReadStream(Stream inner) => _inner = inner;

    private int Buffered => _len - _pos;

    public bool Waits => INetworkStream.Waits(_inner);

    private int TakeBuffered(byte[] buffer, int offset, int count)
    {
        var n = Math.Min(count, Buffered);
        Array.Copy(_buffer, _pos, buffer, offset, n);
        _pos += n;
        return n;
    }

    private bool Fill()
    {
        _pos = 0;
        _len = _inner.Read(_buffer, 0, _buffer.Length);
        return _len != 0;
    }

    public byte[] ReadLine()
    {
        var line = new MemoryStream();
        while (Buffered != 0 || Fill())
        {
            var newline = Array.IndexOf(_buffer, (byte)'\n', _pos, Buffered);
            var end = newline == -1 ? _len : newline + 1;
            line.Write(_buffer, _pos, end - _pos);
            _pos = end;
            if (newline != -1) break;
        }
        return line.ToArray();
    }

    private async Task<bool> FillAsync(CancellationToken ct)
    {
        _pos = 0;
        _len = await _inner.ReadAsync(_buffer, 0, _buffer.Length, ct).ConfigureAwait(false);
        return _len != 0;
    }

    public async Task<byte[]> ReadLineAsync(CancellationToken ct)
    {
        var line = new MemoryStream();
        while (Buffered != 0 || await FillAsync(ct).ConfigureAwait(false))
        {
            var newline = Array.IndexOf(_buffer, (byte)'\n', _pos, Buffered);
            var end = newline == -1 ? _len : newline + 1;
            line.Write(_buffer, _pos, end - _pos);
            _pos = end;
            if (newline != -1) break;
        }
        return line.ToArray();
    }

    public override async Task<int> ReadAsync(byte[] buffer, int offset, int count, CancellationToken ct)
    {
        if (Buffered == 0)
        {
            if (count >= _buffer.Length) return await _inner.ReadAsync(buffer, offset, count, ct).ConfigureAwait(false);
            if (!await FillAsync(ct).ConfigureAwait(false)) return 0;
        }
        return TakeBuffered(buffer, offset, count);
    }

    public override int Read(byte[] buffer, int offset, int count)
    {
        if (Buffered == 0)
        {
            if (count >= _buffer.Length) return _inner.Read(buffer, offset, count);
            if (!Fill()) return 0;
        }
        return TakeBuffered(buffer, offset, count);
    }

    public override long Seek(long offset, SeekOrigin origin)
    {
        if (origin == SeekOrigin.Current) offset -= Buffered;
        _pos = _len = 0;
        return _inner.Seek(offset, origin);
    }

    public override bool CanRead => true;
    public override bool CanSeek => _inner.CanSeek;
    public override bool CanWrite => false;
    public override long Length => _inner.Length;

    public override long Position
    {
        get => _inner.Position - Buffered;
        set => Seek(value, SeekOrigin.Begin);
    }

    public override void Flush() { }
    public override void SetLength(long value) => throw new NotSupportedException();
    public override void Write(byte[] buffer, int offset, int count) => throw new NotSupportedException();
}
