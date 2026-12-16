#nullable enable
using System;
using System.Collections.Generic;

namespace r2CsRuntime;

// Disposal where Rust drops a value (see the transpiler's `transformer::drop_scopes`).

/// The temporaries of a statement: `using var d_tmp = new DropScope();` before the statement,
/// `d_tmp.Track(temp)` in it and `d_tmp.Dispose();` after it. Disposed in the reverse order of
/// creation, as Rust drops temporaries.
public sealed class DropScope : IDisposable
{
    private List<IDisposable>? _values;

    public T Track<T>(T value) where T : IDisposable
    {
        (_values ??= new List<IDisposable>()).Add(value);
        return value;
    }

    public void Dispose()
    {
        if (_values == null) return;
        var values = _values;
        _values = null;
        for (var i = values.Count - 1; i >= 0; i--) values[i].Dispose();
    }
}

/// A binding moved on some paths only: `using var d_x = DropGuard.Of(x);` disposes it at the end
/// of the scope unless `d_x.Move(x)` has taken it out.
public sealed class DropGuard : IDisposable
{
    private IDisposable? _value;

    private DropGuard(IDisposable value) => _value = value;

    public static DropGuard Of(IDisposable value) => new(value);

    public T Move<T>(T value)
    {
        _value = null;
        return value;
    }

    public void Dispose()
    {
        var value = _value;
        _value = null;
        value?.Dispose();
    }
}
