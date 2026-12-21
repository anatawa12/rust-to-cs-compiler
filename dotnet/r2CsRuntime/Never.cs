namespace r2CsRuntime;

/// <summary>
/// The never type <c>!</c> of Rust (also <c>Infallible</c>) where C# needs a type, such as a type argument. It has no
/// values. A function returning <c>!</c> is <c>void</c>.
/// </summary>
public sealed class Never
{
    private Never()
    {
    }
}
