namespace r2CsRuntime;

// i128 and u128 of Rust. netstandard2.0 has no Int128, and the transpiled code only passes them along
// (the i128 methods of serde), so they hold no value yet.
// TODO: the value and the arithmetic, when some code computes with them

/// <summary><c>i128</c> of Rust, without a value yet.</summary>
public readonly struct I128
{
}

/// <summary><c>u128</c> of Rust, without a value yet.</summary>
public readonly struct U128
{
}
