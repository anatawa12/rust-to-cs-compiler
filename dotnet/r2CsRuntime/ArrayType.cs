namespace r2CsRuntime;

/// <summary>
/// The static members of the Rust array type <c>[T; N]</c>, which is <c>T[]</c> in C# and loses N.
/// <c>&lt;[T; N]&gt;::f(..)</c> is emitted as <c>new ArrayType&lt;T&gt;(N).m_F(..)</c>, and
/// implementations of trait functions without <c>self</c> for arrays are extension members of this.
/// </summary>
public readonly struct ArrayType<T>
{
    public readonly nuint Length;

    public ArrayType(nuint length) => Length = length;
}
