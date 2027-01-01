#nullable enable
using System.Globalization;
using System.Numerics;

namespace r2CsRuntime;

// i128 and u128 of Rust. netstandard2.0 has no Int128: the value is a BigInteger in the range of the
// type. The casts wrap like `as` of Rust. There are no operators: the emitter calls the witnesses of
// the comparisons (excore's, by `m_I128Cmp` / `m_U128Cmp` of `Core/CmpImpls.cs`).

/// <summary><c>i128</c> of Rust.</summary>
public readonly struct I128 : System.IEquatable<I128>
{
    public static readonly BigInteger Min = -(BigInteger.One << 127);
    public static readonly BigInteger Max = (BigInteger.One << 127) - 1;

    public readonly BigInteger Value;

    // `i128::MIN` / `i128::MAX`
    public static I128 c_MIN => new(Min);
    public static I128 c_MAX => new(Max);

    public I128(BigInteger value) => Value = Wrap(value);

    // two's complement in 128 bits
    internal static BigInteger Wrap(BigInteger value)
    {
        var bits = value & U128.Mask;
        return bits > Max ? bits - (BigInteger.One << 128) : bits;
    }

    public static explicit operator I128(sbyte v) => new(v);
    public static explicit operator I128(short v) => new(v);
    public static explicit operator I128(int v) => new(v);
    public static explicit operator I128(long v) => new(v);
#if !R2CS_INT_SIZES
    public static explicit operator I128(isize v) => new((long)v);
#endif
    public static explicit operator I128(byte v) => new(v);
    public static explicit operator I128(ushort v) => new(v);
    public static explicit operator I128(uint v) => new(v);
    public static explicit operator I128(ulong v) => new(v);
#if !R2CS_INT_SIZES
    public static explicit operator I128(usize v) => new((ulong)v);
#endif
    public static explicit operator I128(U128 v) => new(v.Value);

    private ulong Low => (ulong)(Value & ulong.MaxValue);
    public static explicit operator sbyte(I128 v) => unchecked((sbyte)v.Low);
    public static explicit operator short(I128 v) => unchecked((short)v.Low);
    public static explicit operator int(I128 v) => unchecked((int)v.Low);
    public static explicit operator long(I128 v) => unchecked((long)v.Low);
#if !R2CS_INT_SIZES
    public static explicit operator isize(I128 v) => unchecked((isize)(long)v.Low);
#endif
    public static explicit operator byte(I128 v) => unchecked((byte)v.Low);
    public static explicit operator ushort(I128 v) => unchecked((ushort)v.Low);
    public static explicit operator uint(I128 v) => unchecked((uint)v.Low);
    public static explicit operator ulong(I128 v) => v.Low;
#if !R2CS_INT_SIZES
    public static explicit operator usize(I128 v) => unchecked((usize)v.Low);
#endif
    public static explicit operator double(I128 v) => (double)v.Value;
    public static explicit operator float(I128 v) => (float)v.Value;

    public bool Equals(I128 other) => Value == other.Value;
    public override bool Equals(object? obj) => obj is I128 other && Equals(other);
    public override int GetHashCode() => Value.GetHashCode();
    public override string ToString() => Value.ToString(CultureInfo.InvariantCulture);
}

/// <summary><c>u128</c> of Rust.</summary>
public readonly struct U128 : System.IEquatable<U128>
{
    public static readonly BigInteger Mask = (BigInteger.One << 128) - 1;
    public static readonly BigInteger Max = Mask;

    public readonly BigInteger Value;

    // `u128::MIN` / `u128::MAX`
    public static U128 c_MIN => new(BigInteger.Zero);
    public static U128 c_MAX => new(Max);

    public U128(BigInteger value) => Value = value & Mask;

    public static explicit operator U128(sbyte v) => new(v);
    public static explicit operator U128(short v) => new(v);
    public static explicit operator U128(int v) => new(v);
    public static explicit operator U128(long v) => new(v);
#if !R2CS_INT_SIZES
    public static explicit operator U128(isize v) => new((long)v);
#endif
    public static explicit operator U128(byte v) => new(v);
    public static explicit operator U128(ushort v) => new(v);
    public static explicit operator U128(uint v) => new(v);
    public static explicit operator U128(ulong v) => new(v);
#if !R2CS_INT_SIZES
    public static explicit operator U128(usize v) => new((ulong)v);
#endif
    public static explicit operator U128(I128 v) => new(v.Value);

    private ulong Low => (ulong)(Value & ulong.MaxValue);
    public static explicit operator sbyte(U128 v) => unchecked((sbyte)v.Low);
    public static explicit operator short(U128 v) => unchecked((short)v.Low);
    public static explicit operator int(U128 v) => unchecked((int)v.Low);
    public static explicit operator long(U128 v) => unchecked((long)v.Low);
#if !R2CS_INT_SIZES
    public static explicit operator isize(U128 v) => unchecked((isize)(long)v.Low);
#endif
    public static explicit operator byte(U128 v) => unchecked((byte)v.Low);
    public static explicit operator ushort(U128 v) => unchecked((ushort)v.Low);
    public static explicit operator uint(U128 v) => unchecked((uint)v.Low);
    public static explicit operator ulong(U128 v) => v.Low;
#if !R2CS_INT_SIZES
    public static explicit operator usize(U128 v) => unchecked((usize)v.Low);
#endif
    public static explicit operator double(U128 v) => (double)v.Value;
    public static explicit operator float(U128 v) => (float)v.Value;

    public bool Equals(U128 other) => Value == other.Value;
    public override bool Equals(object? obj) => obj is U128 other && Equals(other);
    public override int GetHashCode() => Value.GetHashCode();
    public override string ToString() => Value.ToString(CultureInfo.InvariantCulture);
}
