//! Error enums that are exceptions in C# (`r2cs_exception = "VrcGetException"`).
//!
//! A value of the enum is an exception of the class, which is written by hand (it extends
//! `r2CsRuntime.RustException` and has a constructor with the message) and only has the message: the
//! text that the `Display` impl of the enum writes for the variant, made when the variant is
//! constructed. The enum and its variants have no classes. A variant with
//! `r2cs_exception_transparent` (`Io(io::Error)`) is the exception in it, as it is.
//!
//! The code that looks at the variants cannot be transpiled (`r2cs_unsupported_exception_enum`);
//! `Display` and `Debug` give the message.

use crate::codegen::CodeGenerator;
use crate::codegen::body::EirEmitter;
use crate::codegen::body::eir::*;
use crate::codegen::constructable::ConstructableDef;
use crate::codegen::decl::CsFunctionType;
use crate::codegen::diagnostics;
use crate::codegen::item_exclusion::{attr_value, has_attr, r2cs_cs_type};
use crate::codegen::names;
use crate::codegen::output::Code;
use crate::new_eir_node;
use hir::db::HirDatabase;
use hir::{ModuleDef, PathResolution, StructKind};

const UNSUPPORTED: &str = "r2cs_unsupported_exception_enum";

/// The class of `r2cs_exception` of an enum.
fn exception_class(adt: hir::Adt, db: &dyn HirDatabase) -> Option<String> {
    matches!(adt, hir::Adt::Enum(_)).then(|| attr_value(adt, "r2cs_exception", db))?
}

pub fn is_exception_enum(adt: hir::Adt, db: &dyn HirDatabase) -> bool {
    exception_class(adt, db).is_some()
}

fn is_transparent(variant: hir::EnumVariant, db: &dyn HirDatabase) -> bool {
    has_attr(variant, "r2cs_exception_transparent", db)
}

/// The C# type of the values of the ADT, which has no class: that of `r2cs_cs_type`, or the
/// exception of `r2cs_exception` (any exception if it has a transparent variant).
pub fn cs_type_of_adt(adt: hir::Adt, db: &dyn HirDatabase) -> Option<String> {
    if let Some(class) = exception_class(adt, db) {
        let hir::Adt::Enum(e) = adt else { unreachable!() };
        let transparent = e.variants(db).into_iter().any(|v| is_transparent(v, db));
        return Some(if transparent { "System.Exception".into() } else { class });
    }
    r2cs_cs_type(adt, db)
}

/// The name of the method that makes the exception of the variant.
fn constructor_name(variant: hir::EnumVariant, db: &dyn HirDatabase) -> String {
    format!("New{}", variant.name(db).as_str())
}

/// The C# name of the argument of the method for the field.
pub fn field_argument(field: &hir::Field, db: &dyn HirDatabase) -> String {
    names::field_name(field.name(db).as_str())
}

impl<'db> CodeGenerator<'db> {
    /// The method that makes the exception of the variant, or None if it is not a variant of an
    /// enum of `r2cs_exception` or is transparent.
    pub fn exception_constructor(&self, def: &ConstructableDef) -> Option<String> {
        let ConstructableDef::EnumVariant(variant) = *def else {
            return None;
        };
        let adt = def.adt(self.db);
        (is_exception_enum(adt, self.db) && !is_transparent(variant, self.db))
            .then(|| format!("{}.{}", self.adt_name_cs(adt), constructor_name(variant, self.db)))
    }

    /// The C# value of the variant of an enum of `r2cs_exception`, where `{0}` is the fields.
    pub fn exception_variant_value(&self, def: &ConstructableDef) -> Option<String> {
        if !is_exception_enum(def.adt(self.db), self.db) {
            return None;
        }
        Some(match self.exception_constructor(def) {
            Some(constructor) if def.kind(self.db) == StructKind::Unit => format!("{constructor}()"),
            Some(constructor) => format!("{constructor}({{0}})"),
            None => "{0}".to_string(),
        })
    }

    /// `r2cs_cs` of `Display::fmt` and `Debug::fmt` of an enum of `r2cs_exception`: the message.
    pub fn exception_fmt_body(&self, f: hir::Function, impl_: Option<hir::Impl>) -> Option<String> {
        let db = self.db;
        let impl_ = impl_?;
        let trait_ = impl_.trait_(db)?;
        if !["Display", "Debug"].contains(&trait_.name(db).as_str())
            || f.name(db).as_str() != "fmt"
            || !is_exception_enum(impl_.self_ty(db).as_adt()?, db)
        {
            return None;
        }
        let formatter = f.params_without_self(db).first()?.name(db)?;
        Some(format!(
            "{{{}}}.m_WriteStr(r2CsRuntime.Helpers.Str({{self}}.Message))",
            formatter.as_str()
        ))
    }

    /// The class of the methods that make the exceptions of the variants.
    pub fn emit_exception_enum(&self, out: &mut Code, adt: hir::Adt) {
        let db = self.db;
        let (hir::Adt::Enum(e), Some(class)) = (adt, exception_class(adt, db)) else {
            return;
        };
        out.wln(format!("public static partial class {}", names::struct_name(e.name(db).as_str())));
        out.open_brace();
        for variant in e.variants(db) {
            if !is_transparent(variant, db) {
                self.emit_exception_constructor(out, adt, variant, &class);
            }
        }
        out.close_brace();
        out.blank_line();
    }

    fn emit_exception_constructor(
        &self,
        out: &mut Code,
        adt: hir::Adt,
        variant: hir::EnumVariant,
        class: &str,
    ) {
        let db = self.db;
        let fields = variant.fields(db);
        let params = (fields.iter())
            .map(|field| format!("{} {}", self.rust_type_to_cs(&field.ty(db)), field_argument(field, db)))
            .collect::<Vec<_>>();
        out.wln(format!(
            "public static {class} {}({})",
            constructor_name(variant, db),
            params.join(", ")
        ));
        out.open_brace();
        let display = (hir::Impl::all_for_type(db, adt.ty(db)).into_iter())
            .filter(|impl_| impl_.trait_(db).is_some_and(|t| Some(t) == self.lang_items.Display() || t.name(db).as_str() == "Display"))
            .flat_map(|impl_| impl_.items(db))
            .filter_map(|item| item.as_function())
            .find(|f| f.name(db).as_str() == "fmt");
        let location = match hir::HasSource::source(variant, db) {
            Some(source) => self.eir_sem.location(&source.map(|v| syntax::AstNode::syntax(&v).text_range())),
            None => variant.name(db).as_str().to_string(),
        };
        let Some(f) = display else {
            self.unsupported_exception(out, "an enum of `r2cs_exception` without a `Display` impl", location);
            out.close_brace();
            return;
        };
        let eir_fn = self.eir_sem.eir_node(f).unwrap();
        
        let formatter = (f.params_without_self(db).first())
            .and_then(|param| param.name(db))
            .map(|name| names::local_name(name.as_str(), 0))
            .unwrap_or_else(|| "p_0".to_string());
        match self.display_of_variant(eir_fn, variant, &fields) {
            Some(eir_fn) => {
                out.wln(format!(
                    "return new {class}(r2CsRuntime.FmtHelper.FormatterToString({formatter} =>"
                ));
                out.open_brace();
                let mut emitter = EirEmitter::new(self, false, CsFunctionType::Witness);
                emitter.emit_function_body(eir_fn, out);
                out.close_brace();
                out.wln(").ToString());");
                out.close_brace();
                self.deferred_of_function(out, emitter.deferred(), f.module(db));
            }
            None => {
                self.unsupported_exception(
                    out,
                    "`Display` of an enum of `r2cs_exception` that is not a `match self` with an arm for the variant",
                    location,
                );
                out.close_brace();
            }
        }
        out.blank_line();
    }

    fn unsupported_exception(&self, out: &mut Code, message: &str, location: String) {
        diagnostics::error(UNSUPPORTED, message, location);
        out.wln(format!("return {UNSUPPORTED};"));
    }

    /// `fmt` with only the arm of the variant, whose fields are the parameters of the C# method:
    /// `match self { V { a: pat } => body, .. }` → `{ let pat = a; body }`.
    fn display_of_variant(&self, mut f: Fn, variant: hir::EnumVariant, fields: &[hir::Field]) -> Option<Fn> {
        let body = f.as_mut().body.as_mut()?.as_mut();
        let tail = body.tail_expr.take()?;
        let is_item = |stmt: &Stmt| matches!(stmt, Stmt::Item(_));
        let Expr::MatchExpr(match_expr) = tail else {
            return None;
        };
        if !body.statements.as_mut().iter().all(is_item) {
            return None;
        }
        let arms = match_expr.into_inner().match_arm_list.into_inner().arms.into_vec();
        let b = SyntheticBuilder::new(&self.eir_sem, None);
        for arm in arms {
            let arm = arm.into_inner();
            let alternatives = match arm.pat {
                Pat::OrPat(or) => or.into_inner().pats.into_vec(),
                pat => vec![pat],
            };
            for pat in alternatives {
                let Some(pats) = self.field_pats(pat, variant, fields) else {
                    continue;
                };
                if arm.guard.is_some() {
                    return None;
                }
                let lets = (pats.into_iter())
                    .filter(|(_, pat)| !matches!(pat, Pat::WildcardPat(_) | Pat::RestPat(_)))
                    .map(|(field, pat)| {
                        let value = Expr::from(new_eir_node!(RawCodeExpr {
                            code: field_argument(&field, self.db).into(),
                            divergent: false,
                            node_info: b.info(field.ty(self.db)),
                        }));
                        b.let_stmt(pat, value)
                    });
                body.statements = lets.collect::<Vec<_>>().into();
                body.tail_expr = Some(arm.expr);
                return Some(f);
            }
        }
        None
    }

    /// The patterns of the fields, if the pattern is of the variant (or matches everything).
    fn field_pats(
        &self,
        pat: Pat,
        variant: hir::EnumVariant,
        fields: &[hir::Field],
    ) -> Option<Vec<(hir::Field, Pat)>> {
        let is_variant = |path: &Path| {
            matches!(
                self.eir_sem.resolve_pattern_path(path),
                Some(PathResolution::Def(ModuleDef::EnumVariant(v))) if v == variant
            )
        };
        match pat {
            Pat::WildcardPat(_) => Some(vec![]),
            Pat::RefPat(pat) => self.field_pats(pat.into_inner().pat, variant, fields),
            // `V`, imported
            Pat::IdentPat(ident)
                if self.eir_sem.resolve_bind_pat_to_const(&ident) == Some(ModuleDef::EnumVariant(variant)) =>
            {
                Some(vec![])
            }
            Pat::PathPat(path) if is_variant(path.path()) => Some(vec![]),
            Pat::TupleStructPat(pat) if is_variant(pat.path()) => {
                let pats = pat.into_inner().fields.into_vec();
                // the fields after `..` are counted from the end
                let rest = pats.iter().position(|pat| matches!(pat, Pat::RestPat(_)));
                let skipped = (fields.len() + 1).saturating_sub(pats.len());
                Some(
                    (pats.into_iter().enumerate())
                        .filter(|(_, pat)| !matches!(pat, Pat::RestPat(_)))
                        .map(|(i, pat)| match rest {
                            Some(rest) if i > rest => (fields[i + skipped - 1], pat),
                            _ => (fields[i], pat),
                        })
                        .collect(),
                )
            }
            Pat::RecordPat(pat) if is_variant(pat.path()) => {
                let list = pat.into_inner().record_pat_field_list.into_inner();
                (list.fields.into_vec().into_iter())
                    .map(|field| {
                        let name = match field.field_name() {
                            NameOrNameRef::Name(name) => name.text().to_string(),
                            NameOrNameRef::NameRef(name) => name.text().to_string(),
                        };
                        let field = field.into_inner();
                        let hir_field = fields.iter().find(|f| f.name(self.db).as_str() == name)?;
                        Some((*hir_field, field.pat))
                    })
                    .collect()
            }
            _ => None,
        }
    }
}

