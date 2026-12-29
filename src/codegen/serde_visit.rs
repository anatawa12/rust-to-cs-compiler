//! The calls of serde's `Deserializer::deserialize_*` with a visitor of a known type, when the
//! input of serde is fixed to `r2cs_json` (`--serde-json`; see `fixed`): the kind of the value is
//! tested at the call, and only the methods of `Visitor` that the impl has are called, directly on
//! its witness, in place of `deserialize_*` generic over the visitor, which calls ten of them (each
//! a default method in most impls).
//!
//! `deserializer.deserialize_any(visitor)` of a visitor with `visit_bool` and `visit_str` is
//!
//! ```text
//! d.m_IsBool() ? W.m_VisitBool(v, d.m_TakeBool())
//! : d.m_IsString() ? W.m_VisitStr(v, d.m_TakeStr())
//! : Err(d.m_Invalid("a boolean or a string"))
//! ```
//!
//! `deserialize_option`, `deserialize_newtype_struct`, `deserialize_enum` and
//! `deserialize_ignored_any` read the value differently, and are called as they are. Unlike
//! `deserialize_any`, the elements that `visit_seq` or `visit_map` leaves are not an error.
//!
//! The error of another kind has the text that `expecting` of the visitor writes, read from its
//! source, or the type of the value for one that is not a literal.

use crate::codegen::CodeGenerator;
use crate::codegen::output::Code;
use crate::codegen::witness::WitnessGoal;
use hir::HirDisplay;
use ra_internal::{TraitSelection, select_trait_impl};

/// The tests of the kinds: the methods of `Visitor` that take the value, the first that the impl
/// has, and the functions of `r2cs_json::Deserializer` that test the kind and take the value.
const KINDS: &[(&[&str], &str, &str)] = &[
    (&["visit_unit"], "m_IsNull", ""),
    (&["visit_bool"], "m_IsBool", "m_TakeBool"),
    (&["visit_u64"], "m_IsU64", "m_TakeU64"),
    (&["visit_i64"], "m_IsI64", "m_TakeI64"),
    (&["visit_f64"], "m_IsF64", "m_TakeF64"),
    (&["visit_string"], "m_IsString", "m_TakeString"),
    // without `visit_string`, whose default calls `visit_str`
    (&["visit_borrowed_str", "visit_str"], "m_IsString", "m_TakeStr"),
    (&["visit_seq"], "m_IsSeq", "m_TakeSeq"),
    (&["visit_map"], "m_IsMap", "m_TakeMap"),
];

const METHODS: &[&str] = &[
    "deserialize_any", "deserialize_bool", "deserialize_i8", "deserialize_i16", "deserialize_i32",
    "deserialize_i64", "deserialize_u8", "deserialize_u16", "deserialize_u32", "deserialize_u64",
    "deserialize_f32", "deserialize_f64", "deserialize_char", "deserialize_str",
    "deserialize_string", "deserialize_bytes", "deserialize_byte_buf", "deserialize_unit",
    "deserialize_unit_struct", "deserialize_seq", "deserialize_tuple", "deserialize_tuple_struct",
    "deserialize_map", "deserialize_struct", "deserialize_identifier",
];

/// A call of `deserialize_*` that visits directly.
pub struct DirectVisit {
    /// The type of the witness of the visitor.
    witness: String,
    /// What the visitor expects, for the error.
    expected: String,
    /// The method of the visitor, the test of the kind, and the function that takes the value.
    visits: Vec<(String, &'static str, &'static str)>,
}

impl DirectVisit {
    /// The C# expression of the call, of the type `result` (a `Result`).
    pub fn emit(&self, deserializer: Code, visitor: Code, result: &str) -> Code {
        let mut code = String::new();
        for (method, is, take) in &self.visits {
            let value = if take.is_empty() { String::new() } else { format!(", r2cs_d.{take}()") };
            code += &format!("r2cs_d.{is}() ? default({}).{method}(r2cs_v{value}) : ", self.witness);
        }
        code += &format!("{result}.v_Err.ctor(r2cs_d.m_Invalid(\"{}\"))", crate::codegen::body::escape_cs(&self.expected));
        code!("((", deserializer, ") switch { var r2cs_d => (", visitor, ") switch { var r2cs_v => ", code, " } })")
    }
}

impl<'db> CodeGenerator<'db> {
    /// The direct visit of a call of `f` with the receiver and the visitor of the types, if it is
    /// one (see the module documentation).
    pub fn direct_visit(
        &self,
        f: hir::Function,
        deserializer: &hir::Type<'db>,
        visitor: &hir::Type<'db>,
    ) -> Option<DirectVisit> {
        let db = self.db;
        let hir::ItemContainer::Trait(trait_) = hir::HasContainer::container(&f, db) else { return None };
        if trait_.name(db).as_str() != "Deserializer" || !METHODS.contains(&f.name(db).as_str()) {
            return None;
        }
        let fixed = self.fixed_type_of_trait(trait_)?;
        let deserializer = self.map_fixed(deserializer).unwrap_or_else(|| deserializer.clone());
        if deserializer.as_adt() != fixed.as_adt() {
            return None;
        }
        visitor.as_adt()?;
        let in_de = |name: &str| {
            (trait_.module(db).declarations(db).into_iter()).find_map(|def| match def {
                hir::ModuleDef::Trait(t) if t.name(db).as_str() == name => Some(t),
                _ => None,
            })
        };
        let visitor = self.map_fixed(visitor).unwrap_or_else(|| visitor.clone());
        let goal = WitnessGoal::new(in_de("Visitor")?, vec![visitor.clone()]);
        let TraitSelection::Impl { impl_, .. } = select_trait_impl(db, goal.trait_, &goal.args) else {
            return None;
        };
        let has = |name: &str| {
            (goal.trait_.items(db).into_iter())
                .filter_map(|item| item.as_function())
                .find(|g| g.name(db).as_str() == name && self.impl_overrides(impl_, *g))
        };
        let mut visits: Vec<(String, &str, &str)> = Vec::new();
        for (methods, is, take) in KINDS {
            if visits.iter().any(|(_, other, _)| other == is) {
                continue;
            }
            if let Some(method) = methods.iter().find_map(|name| has(name)) {
                visits.push((self.function_name(method), *is, *take));
            }
        }
        Some(DirectVisit { witness: self.witness_call_type_cs(&goal), expected: self.expecting(impl_), visits })
    }

    /// The text of the literal that `expecting` of the `Visitor` impl writes, or the type of its
    /// value.
    fn expecting(&self, impl_: hir::Impl) -> String {
        let db = self.db;
        let text = (impl_.items(db).into_iter())
            .filter_map(|item| item.as_function())
            .find(|f| f.name(db).as_str() == "expecting")
            .and_then(|f| hir::HasSource::source(f, db))
            .and_then(|source| super::serde_identifier::expecting_text(source.value.body()?))
            .filter(|text| !text.contains('{'));
        text.unwrap_or_else(|| {
            (impl_.items(db).into_iter())
                .find_map(|item| match item {
                    hir::AssocItem::TypeAlias(alias) if alias.name(db).as_str() == "Value" => Some(alias.ty(db)),
                    _ => None,
                })
                .map(|ty| ty.display(db, hir::DisplayTarget::from_crate(db, self.krate.into())).to_string())
                .unwrap_or_default()
        })
    }
}
