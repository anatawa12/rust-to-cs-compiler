//! String literals as static fields of `{crate}.Literals`, so that the C# side does not encode
//! them to UTF-8 at run time.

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
        out.w(format!("public static partial class {} ", self.literals_class()));
        out.open_brace();
        out.w("internal static class Literals ");
        out.open_brace();
        // sorted by name, so that the output does not depend on the order of the code
        for (name, value) in literals.iter() {
            let bytes = (value.bytes()).map(|b| format!(" {b},")).collect::<String>();
            out.wln(format!(
                "internal static readonly RustStr {name} = new(new byte[] {{{bytes} }}); // \"{}\"",
                escape_cs(value)
            ));
        }
        out.close_brace();
        out.close_brace();
    }
}
