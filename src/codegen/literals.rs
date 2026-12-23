//! String literals as slices of one array of the UTF-8 bytes of all of them in `{crate}.Literals`,
//! so that the C# side does not encode them at run time. A literal is made where it is used
//! (`Literals.S(offset << 12 | length)`, a struct without allocation), not kept in a static field:
//! a field and its initialization in the static constructor are about 30 bytes, more than a use
//! (most literals are used once or twice).

use super::CodeGenerator;
use super::body::escape_cs;
use super::diagnostics;
use super::output::Code;

/// The field name, from the string alone: the leading ASCII alphanumerics and a short hash.
/// Adding a literal does not rename the others.
fn field_name(value: &str) -> String {
    let prefix = (value.chars())
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect::<String>();
    // FNV-1a: stable between runs and Rust versions, unlike DefaultHasher
    let hash = (value.bytes()).fold(0x811c9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x01000193));
    let hash = (hash >> 16) ^ (hash & 0xffff);
    if prefix.is_empty() {
        format!("lit_{hash:04x}")
    } else {
        format!("lit_{prefix}_{hash:04x}")
    }
}

impl<'db> CodeGenerator<'db> {
    /// The C# expression for a Rust string literal.
    pub(crate) fn string_literal(&self, value: &str) -> String {
        let name = field_name(value);
        let mut literals = self.string_literals.borrow_mut();
        match literals.get(&name) {
            Some(existing) if existing != value => {
                // the C# build fails too: two fields with the same name
                diagnostics::error(
                    "r2cs_unsupported_literal_name_collision",
                    format_args!(
                        "string literals {:?} and {existing:?} have the same field name {name}",
                        value
                    ),
                    "<unknown>",
                );
            }
            Some(_) => {}
            None => {
                literals.insert(name.clone(), value.to_owned());
            }
        }
        // a marker, replaced in `emit_literals` once the offsets are known
        format!("{}.Literals.{name}", self.literals_class())
    }

    fn literals_class(&self) -> String {
        self.mod_simple_name(self.krate.root_module(self.db))
    }

    pub(super) fn emit_literals(&self, out: &mut Code) {
        let literals = self.string_literals.borrow();
        if literals.is_empty() {
            return;
        }
        // Sorted by name, so that the offsets do not depend on the order of the code.
        let mut offset = 0;
        let mut slices = std::collections::HashMap::new();
        let mut bytes = String::new();
        for (name, value) in literals.iter() {
            slices.insert(name.as_str(), (offset, value.len()));
            bytes.extend(value.bytes().map(|b| format!("{b},")));
            offset += value.len();
        }
        let prefix = format!("{}.Literals.", self.literals_class());
        out.replace_identifiers_after(&prefix, |name| {
            let &(offset, len) = slices.get(name)?;
            Some(if len < 1 << 12 && offset < 1 << 19 {
                format!("{prefix}S({}/*{name}*/)", offset << 12 | len)
            } else {
                format!("{prefix}L({offset}, {len}/*{name}*/)")
            })
        });
        out.w(format!("public static partial class {} ", self.literals_class()));
        out.open_brace();
        out.w("internal static class Literals ");
        out.open_brace();
        // an array initializer is a data field of its own with a long name, and its creation is
        // more IL than taking a slice
        out.wln(format!("private static readonly byte[] bytes = new byte[] {{{bytes}}};"));
        out.wln("internal static RustStr S(int slice) => RustStr.Literal(bytes, slice >> 12, slice & 0xfff);");
        out.wln("internal static RustStr L(int offset, int len) => RustStr.Literal(bytes, offset, len);");
        for (name, value) in literals.iter() {
            out.wln(format!("// {name}: \"{}\"", escape_cs(value)));
        }
        out.close_brace();
        out.close_brace();
    }
}
