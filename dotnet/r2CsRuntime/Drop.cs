#nullable enable
using System;
using System.Collections.Generic;

namespace r2CsRuntime;

// Disposal where Rust drops a value (see the transpiler's `transformer::drop_scopes`).

/// The temporaries of a statement: `using var d_tmp = new DropScope();` before the statement,
/// `d_tmp.Track(temp)` in it and `d_tmp.Dispose();` after it, or `d_tmp.CloseScope(value)` where
/// Rust drops them inside the statement. Disposed in the reverse order of creation, as Rust drops
/// temporaries. `using var` disposes them when an exception leaves the statement.
public sealed class DropScope : IDisposable
{
    private List<IDisposable>? _values;

    public T Track<T>(T value) where T : IDisposable
    {
        (_values ??= new List<IDisposable>()).Add(value);
        return value;
    }

    /// Disposes the temporaries right after `value` is made (an `if` / `while` condition, a block
    /// tail, a returned value), and returns it. The scope can track again: a `while` condition
    /// uses it on each iteration.
    public T CloseScope<T>(T value)
    {
        Dispose();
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
