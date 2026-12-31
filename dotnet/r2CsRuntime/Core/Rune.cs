namespace VrcGetVpm;

/// <summary>
///  Corresponds to char in rust.
/// </summary>
public struct Rune : IEquatable<Rune>, IComparable<Rune>
{
    public int CompareTo(Rune other) => Value.CompareTo(other.Value);

    public int Value;

    public static implicit operator Rune(char v) => new Rune { Value = v };

    public override string ToString() => char.ConvertFromUtf32(Value);

    public static bool operator==(Rune a, Rune b) => a.Value == b.Value;
    public static bool operator!=(Rune a, Rune b) => a.Value != b.Value;
    public bool Equals(Rune other) => this == other;
    public override bool Equals(object? obj) => obj is Rune other && Equals(other);
    public override int GetHashCode() => Value.GetHashCode();

    public static Rune Of(int b) => new Rune { Value = b };

    public static crt_Core.mod_Option.s_Option<Rune> m_FromU32(uint c) => c switch
    {
        (>= 0x0000 and <= 0xD7FF) or >= 0xE000 and <= 0x10FFFF => crt_Core.mod_Option.s_Option<Rune>.Some(new Rune { Value = (int)c }),
        _ => crt_Core.mod_Option.s_Option<Rune>.None,
    };
}
