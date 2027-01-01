#!/usr/bin/env python3
"""Generates IntArith.cs: wrapping_* / checked_* / saturating_* / overflowing_* of the integers.

netstandard2.0 has no generic math, so each integer type gets its own methods. Run
`python3 IntArith.gen.py > IntArith.cs` in this directory after changing this script.
"""

# (C# type, signed, how add/sub/mul detect overflow)
#   "int": computed in int, range-checked (byte, sbyte, short, ushort)
#   "long": computed in long, range-checked (int, uint)
#   "s64" / "u64": 64-bit formulas
#   "nint" / "nuint": as long / ulong, range-checked for 32-bit platforms
TYPES = [
    ("sbyte", True, "int"),
    ("byte", False, "int"),
    ("short", True, "int"),
    ("ushort", False, "int"),
    ("int", True, "long"),
    ("uint", False, "long"),
    ("long", True, "s64"),
    ("ulong", False, "u64"),
    ("nint", True, "nint"),
    ("nuint", False, "nuint"),
]

OPS = [("Add", "+"), ("Sub", "-"), ("Mul", "*")]


def min_of(t):
    # netstandard2.0 has no nint.MinValue etc.
    return {"nint": "NativeIntRange.NintMin", "nuint": "NativeIntRange.NuintMin"}.get(t, f"{t}.MinValue")


def max_of(t):
    return {"nint": "NativeIntRange.NintMax", "nuint": "NativeIntRange.NuintMax"}.get(t, f"{t}.MaxValue")


def option(t):
    return f"crt_Core.mod_Option.s_Option<{t}>"


def overflowing(t, kind, name, op):
    """The body of `Overflowing{name}`, returning `(T, bool)`."""
    if kind in ("int", "long"):
        wide = kind
        return (
            f"var r = ({wide})a {op} ({wide})b;\n"
            f"return (unchecked(({t})r), r < {min_of(t)} || r > {max_of(t)});"
        )
    if kind in ("s64", "nint"):
        base = "long"
        lines = [f"var la = (long)a; var lb = (long)b;"]
        if name == "Add":
            lines.append("var r = unchecked(la + lb);")
            lines.append("var o = ((la ^ r) & (lb ^ r)) < 0;")
        elif name == "Sub":
            lines.append("var r = unchecked(la - lb);")
            lines.append("var o = ((la ^ lb) & (la ^ r)) < 0;")
        else:
            lines.append("var r = unchecked(la * lb);")
            lines.append(
                "var o = la != 0 && lb != 0 && (lb == -1 ? la == long.MinValue : la == -1 ? lb == long.MinValue : r / lb != la);"
            )
    else:
        base = "ulong"
        lines = [f"var la = (ulong)a; var lb = (ulong)b;"]
        if name == "Add":
            lines.append("var r = unchecked(la + lb);")
            lines.append("var o = r < la;")
        elif name == "Sub":
            lines.append("var r = unchecked(la - lb);")
            lines.append("var o = la < lb;")
        else:
            lines.append("var r = unchecked(la * lb);")
            lines.append("var o = la != 0 && r / la != lb;")
    if kind in ("nint", "nuint"):
        lines.append(f"o |= r < ({base}){min_of(t)} || r > ({base}){max_of(t)};")
    lines.append(f"return (unchecked(({t})r), o);")
    return "\n".join(lines)


def gen_type(t, signed, kind):
    some = f"{option(t)}.Some"
    none = f"{option(t)}.None"
    out = [f"public static class {t.capitalize()}ArithExt", "{"]

    def method(sig, body):
        lines = body.split("\n")
        if len(lines) == 1 and lines[0].startswith("return "):
            out.append(f"    {sig} => {lines[0][len('return '):]}")
        else:
            out.append(f"    {sig}")
            out.append("    {")
            out.extend(f"        {line}" for line in lines)
            out.append("    }")

    for name, op in OPS:
        method(
            f"public static ({t}, bool) m_Overflowing{name}(this {t} a, {t} b)",
            overflowing(t, kind, name, op),
        )
        method(
            f"public static {t} m_Wrapping{name}(this {t} a, {t} b)",
            f"return a.m_Overflowing{name}(b).Item1;",
        )
        method(
            f"public static {option(t)} m_Checked{name}(this {t} a, {t} b)",
            f"var (r, o) = a.m_Overflowing{name}(b);\nreturn o ? {none} : {some}(r);",
        )
        if name == "Add":
            bound = f"b < 0 ? {min_of(t)} : {max_of(t)}" if signed else f"{max_of(t)}"
        elif name == "Sub":
            bound = f"b < 0 ? {max_of(t)} : {min_of(t)}" if signed else f"{min_of(t)}"
        else:
            bound = f"(a < 0) != (b < 0) ? {min_of(t)} : {max_of(t)}" if signed else f"{max_of(t)}"
        method(
            f"public static {t} m_Saturating{name}(this {t} a, {t} b)",
            f"var (r, o) = a.m_Overflowing{name}(b);\nreturn o ? {bound} : r;",
        )

    # division by zero throws DivideByZeroException, as Rust panics
    if signed:
        method(f"public static {t} m_WrappingNeg(this {t} a)", f"return unchecked(({t})(0 - a));")
        method(f"public static {t} m_WrappingAbs(this {t} a)", f"return a < 0 ? a.m_WrappingNeg() : a;")
        method(
            f"public static {option(t)} m_CheckedNeg(this {t} a)",
            f"return a == {min_of(t)} ? {none} : {some}(({t})(0 - a));",
        )
        method(
            f"public static {t} m_WrappingDiv(this {t} a, {t} b)",
            f"return b == -1 ? a.m_WrappingNeg() : ({t})(a / b);",
        )
        method(
            f"public static {option(t)} m_CheckedDiv(this {t} a, {t} b)",
            f"return b == 0 || (b == -1 && a == {min_of(t)}) ? {none} : {some}(({t})(a / b));",
        )
        method(
            f"public static {t} m_WrappingRem(this {t} a, {t} b)",
            f"return b == -1 ? ({t})0 : ({t})(a % b);",
        )
        method(
            f"public static {option(t)} m_CheckedRem(this {t} a, {t} b)",
            f"return b == 0 || (b == -1 && a == {min_of(t)}) ? {none} : {some}(({t})(a % b));",
        )
    else:
        method(f"public static {t} m_WrappingNeg(this {t} a)", f"return unchecked(({t})(({t})0 - a));")
        method(
            f"public static {option(t)} m_CheckedNeg(this {t} a)",
            f"return a == 0 ? {some}(a) : {none};",
        )
        method(f"public static {t} m_WrappingDiv(this {t} a, {t} b)", f"return ({t})(a / b);")
        method(
            f"public static {option(t)} m_CheckedDiv(this {t} a, {t} b)",
            f"return b == 0 ? {none} : {some}(({t})(a / b));",
        )
        method(f"public static {t} m_WrappingRem(this {t} a, {t} b)", f"return ({t})(a % b);")
        method(
            f"public static {option(t)} m_CheckedRem(this {t} a, {t} b)",
            f"return b == 0 ? {none} : {some}(({t})(a % b));",
        )
    out.append("")
    out.append(f"    extension({t})")
    out.append("    {")
    out.append(f"        public static {t} c_MIN => {min_of(t)};")
    out.append(f"        public static {t} c_MAX => {max_of(t)};")
    out.append("    }")
    out.append("}")
    return "\n".join(out)


# `usize` as `int` (R2CS_INT_SIZES): the methods whose results differ from the ones of `i32`, which
# the transpiler calls by these names for the values of `usize`. The range is `0..=int.MaxValue`, and
# the wrapping ones wrap in it (modulo 2^31).
USIZE = f"""public static class UsizeArithExt
{{
""" + "".join(
    f"""    public static (int, bool) m_Overflowing{name}Usize(this int a, int b)
    {{
        var r = (long)a {op} b;
        return (unchecked((int)r) & int.MaxValue, r < 0 || r > int.MaxValue);
    }}
    public static int m_Wrapping{name}Usize(this int a, int b) => a.m_Overflowing{name}Usize(b).Item1;
    public static {option("int")} m_Checked{name}Usize(this int a, int b)
    {{
        var (r, o) = a.m_Overflowing{name}Usize(b);
        return o ? {option("int")}.None : {option("int")}.Some(r);
    }}
    public static int m_Saturating{name}Usize(this int a, int b)
    {{
        var (r, o) = a.m_Overflowing{name}Usize(b);
        return o ? {bound} : r;
    }}
"""
    for (name, op), bound in zip(OPS, ["int.MaxValue", "0", "int.MaxValue"])
) + f"""    public static {option("int")} m_CheckedNegUsize(this int a) => a == 0 ? {option("int")}.Some(a) : {option("int")}.None;
    public static {option("int")} m_CheckedDivUsize(this int a, int b) => a.m_CheckedDiv(b);
    public static {option("int")} m_CheckedRemUsize(this int a, int b) => a.m_CheckedRem(b);
    public static int m_WrappingNegUsize(this int a) => unchecked(-a) & int.MaxValue;
    public static int m_WrappingDivUsize(this int a, int b) => a / b;
    public static int m_WrappingRemUsize(this int a, int b) => a % b;
}}"""

print("// Generated by IntArith.gen.py. Do not edit manually.")
print("#nullable enable")
print("namespace VrcGetVpm;")
for t, signed, kind in TYPES:
    if t in ("nint", "nuint"):
        continue
    print()
    print(gen_type(t, signed, kind))
print()
print("#if R2CS_INT_SIZES")
print(USIZE)
print("#else")
print("""internal static class NativeIntRange
{
    public static readonly nint NintMin = System.IntPtr.Size == 8 ? unchecked((nint)long.MinValue) : int.MinValue;
    public static readonly nint NintMax = System.IntPtr.Size == 8 ? unchecked((nint)long.MaxValue) : int.MaxValue;
    public static readonly nuint NuintMin = 0;
    public static readonly nuint NuintMax = System.IntPtr.Size == 8 ? unchecked((nuint)ulong.MaxValue) : uint.MaxValue;
}""")
for t, signed, kind in TYPES:
    if t in ("nint", "nuint"):
        print()
        print(gen_type(t, signed, kind))
print("#endif")
