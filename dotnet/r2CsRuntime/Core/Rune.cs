namespace VrcGetVpm;

/// <summary>
///  Corresponds to char in rust.
/// </summary>
public struct Rune : IEquatable<Rune>
{
    public int Value;

    public static implicit operator Rune(char v) => new Rune { Value = v };

    public RustStr EncodeUtf8() => new(ToBytes());

    public byte[] ToBytes()
    {
        if (Value <= 0x7F)
            return [(byte)Value];
        if (Value <= 0x7FF)
            return [(byte)(((Value >> 6) & 0x1F) | 0xC0), (byte)(((Value >> 0) & 0x3F) | 0x80)];
        if (Value <= 0xFFFF)
            return
            [
                (byte)(((Value >> 12) & 0x0F) | 0xE0),
                (byte)(((Value >> 6) & 0x3F) | 0x80),
                (byte)(((Value >> 0) & 0x3F) | 0x80),
            ];
        return
        [
            (byte)(((Value >> 18) & 0x07) | 0xF0),
            (byte)(((Value >> 12) & 0x3F) | 0x80),
            (byte)(((Value >> 6) & 0x3F) | 0x80),
            (byte)(((Value >> 0) & 0x3F) | 0x80),
        ];
    }

    public static bool operator==(Rune a, Rune b) => a.Value == b.Value;
    public static bool operator!=(Rune a, Rune b) => a.Value != b.Value;
    public bool Equals(Rune other) => this == other;
    public override bool Equals(object? obj) => obj is Rune other && Equals(other);
    public override int GetHashCode() => Value.GetHashCode();

    public static Rune Of(int b) => new Rune { Value = b };

    public static crt_Core.mod_Option.s_Option<Rune> m_FromU32(uint c) => c switch
    {
        (>= 0x0000 and <= 0xD7FF) or >= 0xE000 and <= 0x10FFFF => crt_Core.mod_Option.s_Option<Rune>.v_Some.ctor(new Rune { Value = (int)c }),
        _ => crt_Core.mod_Option.s_Option<Rune>.v_None.instance,
    };
}
