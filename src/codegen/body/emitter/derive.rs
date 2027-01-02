//! Generates bodies of builtin derive impls (`#[derive(Clone, PartialEq, ...)]`).
//!
//! rust-analyzer does not expand builtin derives into bodies, so we generate them here
//! by calling the trait method for each field.

use super::*;
use crate::codegen::output::Code;
use hir::HasSource;
use syntax::AstNode;
use syntax::ast::HasAttrs;

/// A variant (or the struct itself) with C# expressions to access its fields.
struct VariantFields<'db> {
    def: ConstructableDef,
    cs_name: String,
    /// (field, field type, C# expression to access the field of self, of other)
    fields: Vec<(hir::Field, Type<'db>, String, String)>,
    /// Pattern binding the fields of self / other. None for structs.
    self_pat: Option<String>,
    other_pat: Option<String>,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum DeriveKind {
    Clone,
    PartialEq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    Debug,
}

impl<'g, 'db> EirEmitter<'g, 'db> {
    /// Emits the body of builtin derive method `base_method` (the trait's method) for `impl_`.
    ///
    /// `generics` are the generic arguments the signature is instantiated with:
    /// trait generic arguments (including Self) followed by the method's own generic parameters.
    ///
    /// Returns false if the derive is not supported; nothing is emitted in that case.
    pub fn emit_builtin_derive_body(
        &self,
        impl_: hir::Impl,
        trait_: hir::Trait,
        base_method: hir::Function,
        generics: &[Type<'db>],
        out: &mut Code,
    ) -> bool {
        let db = self.db;
        let lang = self.lang_items;
        let name = base_method.name(db);
        let kind = match name.as_str() {
            "clone" if Some(trait_) == lang.Clone() => DeriveKind::Clone,
            "eq" if Some(trait_) == lang.PartialEq() => DeriveKind::PartialEq,
            "hash" if Some(trait_) == lang.Hash() => DeriveKind::Hash,
            "partial_cmp" if Some(trait_) == lang.PartialOrd() => DeriveKind::PartialOrd,
            "cmp" if Some(trait_) == lang.Ord() => DeriveKind::Ord,
            "default" if Some(trait_) == lang.Default() => DeriveKind::Default,
            "fmt" if Some(trait_) == lang.Debug() => DeriveKind::Debug,
            _ => return false,
        };

        let self_ty = impl_.self_ty(db);
        let Some(adt) = self_ty.as_adt() else {
            return false;
        };
        let ty_args = self_ty.expect_adt_of(adt);
        let defs: Vec<ConstructableDef> = match adt {
            hir::Adt::Struct(s) => vec![s.into()],
            hir::Adt::Enum(e) => (e.variants(db).into_iter())
                .filter(|&v| !crate::codegen::item_exclusion::is_skipped_variant(v, db))
                .map(Into::into)
                .collect(),
            hir::Adt::Union(_) => return false,
        };
        let is_enum = matches!(adt, hir::Adt::Enum(_));
        // the method of a witness struct takes the value as its first parameter
        let witness = self.cg.is_witness_trait(trait_);
        let this = if witness { "self" } else { "this" };

        let params = base_method.params_without_self(db);
        let param_name = |i: usize| {
            params[i]
                .name(db)
                .map(|n| names::local_name(n.as_str(), 0))
                .unwrap_or_else(|| format!("p_{i}"))
        };
        let other = match kind {
            DeriveKind::PartialEq | DeriveKind::PartialOrd | DeriveKind::Ord => param_name(0),
            _ => String::new(),
        };

        let variants = defs
            .iter()
            .enumerate()
            .map(|(vi, &def)| {
                let cs_name = self.constructable_name_cs(&Constructable::new(def, ty_args.clone()));
                let fields = def.fields(db);
                let fields = fields
                    .into_iter()
                    .enumerate()
                    .map(|(fi, field)| {
                        let ty = field.ty_in(db, &self_ty);
                        let (s, o) = if is_enum {
                            (format!("d_s{vi}_{fi}"), format!("d_o{vi}_{fi}"))
                        } else {
                            let cs_field = self.field_name(&field);
                            (format!("{this}.{cs_field}"), format!("{other}.{cs_field}"))
                        };
                        (field, ty, s, o)
                    })
                    .collect::<Vec<_>>();
                let pat = |prefix: &str| {
                    let binds = fields.iter().enumerate().map(|(fi, (field, ..))| {
                        format!("{}: var d_{prefix}{vi}_{fi}", self.field_name(field))
                    });
                    let constructable = Constructable::new(def, ty_args.clone());
                    let binds = binds.map(Code::from).collect();
                    self.cg.constructable_pattern_cs(&constructable, binds, true).finish()
                };
                VariantFields {
                    def,
                    self_pat: is_enum.then(|| pat("s")),
                    other_pat: is_enum.then(|| pat("o")),
                    cs_name,
                    fields,
                }
            })
            .collect::<Vec<_>>();

        // generic arguments for calling the same trait method on a field
        let trait_arg_count = generics.len() - base_method_own_generics(base_method, db);
        let call = |field_ty: &Type<'db>, args: Vec<Code>| -> Code {
            // A type parameter of the type cannot have the bound of the derive impl in C#
            // (e.g. `T: Clone` of `impl<T: Clone> Clone for Foo<T>`), so dispatch at runtime. The
            // witness of a witness trait is a type parameter of the witness struct.
            if !witness
                && self.is_type_param_like(field_ty)
                && let Some(helper) = match kind {
                    // Clone is a witness trait
                    DeriveKind::Clone => None,
                    DeriveKind::PartialEq => Some("Eq"),
                    DeriveKind::Hash => Some("Hash"),
                    DeriveKind::PartialOrd => Some("PartialCmp"),
                    DeriveKind::Ord => Some("Cmp"),
                    // Debug is a witness trait
                    DeriveKind::Debug => None,
                    DeriveKind::Default => None,
                }
            {
                return code!("TraitHelper.", helper, "(", join(args, ", "), ")");
            }
            let mut fn_generics = vec![field_ty.clone(); trait_arg_count];
            fn_generics.extend(generics[trait_arg_count..].iter().cloned());
            let resolved = self.resolve_function(base_method, fn_generics);
            self.emit_call_expr(resolved, args.into_iter())
        };

        let unreachable = "throw new System.InvalidOperationException(\"unreachable\");";

        match kind {
            // shared: nothing changes it
            DeriveKind::Clone if crate::codegen::item_exclusion::is_immutable(adt, db) => {
                out.wln(code!("return ", this, ";"));
            }
            DeriveKind::Clone => {
                for v in &variants {
                    let values = v
                        .fields
                        .iter()
                        .map(|(_, ty, s, _)| {
                            // shared references are Copy: cloning one does not clone the referent
                            if matches!(ty.as_reference(), Some((_, hir::Mutability::Shared))) {
                                code!(s.as_str())
                            } else {
                                call(ty, vec![s.as_str().into()])
                            }
                        })
                        .collect::<Vec<_>>();
                    let construct = self.construct_code(v, &ty_args, values);
                    match &v.self_pat {
                        Some(pat) => {
                            out.wln(code!("if (", this, " is ", pat, ") return ", construct, ";"))
                        }
                        None => out.wln(code!("return ", construct, ";")),
                    };
                }
                if is_enum {
                    out.wln(unreachable);
                }
            }
            DeriveKind::PartialEq => {
                for v in &variants {
                    let eqs = v
                        .fields
                        .iter()
                        .map(|(_, ty, s, o)| call(ty, vec![s.as_str().into(), o.as_str().into()]))
                        .collect::<Vec<_>>();
                    let value = if eqs.is_empty() {
                        code!("true")
                    } else {
                        code!(join(eqs, " && "))
                    };
                    match (&v.self_pat, &v.other_pat) {
                        (Some(s), Some(o)) => out.wln(code!(
                            "if (",
                            this,
                            " is ",
                            s,
                            " && ",
                            other,
                            " is ",
                            o,
                            ") return ",
                            value,
                            ";"
                        )),
                        _ => out.wln(code!("return ", value, ";")),
                    };
                }
                if is_enum {
                    out.wln("return false;");
                }
            }
            DeriveKind::Hash => {
                let state = param_name(0);
                // the discriminant is hashed as an `isize`, by `Hasher::write_isize` of the
                // witness of `H: Hasher`
                let isize_cs = if self.cg.int_sizes { "int" } else { "nint" };
                let write_isize = |vi: usize| -> String {
                    let h = generic_types(&hir::GenericDef::from(base_method).params0(db)).next();
                    let hasher = h.and_then(|h| h.trait_bounds_with_args(db).into_iter().next());
                    match hasher {
                        Some((hasher, _)) if witness => {
                            let goal = crate::codegen::witness::WitnessGoal::new(
                                hasher,
                                vec![generics[trait_arg_count].clone()],
                            );
                            let receiver = self.cg.witness_receiver_cs(&goal, "m_WriteIsize");
                            format!("{receiver}.m_WriteIsize({state}, ({isize_cs}){vi});")
                        }
                        _ => format!("{state}.m_WriteIsize(({isize_cs}){vi});"),
                    }
                };
                for (vi, v) in variants.iter().enumerate() {
                    let mut body = Code::new();
                    if is_enum {
                        body.wln(write_isize(vi));
                    }
                    for (_, ty, s, _) in &v.fields {
                        body.wln(code!(
                            call(ty, vec![s.as_str().into(), state.as_str().into()]),
                            ";"
                        ));
                    }
                    body.wln("return;");
                    match &v.self_pat {
                        Some(pat) => {
                            out.wln(code!("if (", this, " is ", pat, ")"));
                            out.open_brace();
                            out.w(body);
                            out.close_brace();
                        }
                        None => {
                            out.w(body);
                        }
                    }
                }
                if is_enum {
                    out.wln(unreachable);
                }
            }
            DeriveKind::PartialOrd | DeriveKind::Ord => {
                let ret_ty = base_method.ret_ty(db);
                let (ordering_ty, wrap_some): (Type<'db>, Box<dyn Fn(Code) -> Code>) =
                    if kind == DeriveKind::PartialOrd {
                        let (option, args) = ret_ty.expect_adt_with_args();
                        let ordering_ty = args.into_iter().flatten().next().unwrap();
                        let hir::Adt::Enum(option) = option else {
                            panic!("partial_cmp returns non-enum")
                        };
                        let some = self.variant_by_name(option, "Some");
                        let some = self.cg.constructor_cs(&Constructable::new(
                            some.into(),
                            vec![ordering_ty.clone()],
                        ));
                        (
                            ordering_ty,
                            Box::new(move |c| code!(some.as_str(), "(", c, ")")),
                        )
                    } else {
                        (ret_ty, Box::new(|c| c))
                    };
                let Some(hir::Adt::Enum(ordering)) = ordering_ty.as_adt() else {
                    panic!("Ordering is not an enum");
                };
                let ordering_value = |name: &str| {
                    let v = self.variant_by_name(ordering, name);
                    fcode!("{}", self.cg.unit_value_cs(&Constructable::new(v.into(), vec![])))
                };
                let is_equal: &str = if kind == DeriveKind::PartialOrd {
                    "d_c.m_IsSomeAnd(d_x => d_x.m_IsEq())"
                } else {
                    "d_c.m_IsEq()"
                };

                if is_enum {
                    let index_of = |target: &str| {
                        let mut code = String::new();
                        for (vi, v) in variants.iter().enumerate().take(variants.len() - 1) {
                            let constructable = Constructable::new(v.def, ty_args.clone());
                            let pat = self.cg.constructable_pattern_cs(&constructable, vec![], true).finish();
                            code += &format!("{target} is {pat} ? {vi} : ");
                        }
                        code += &format!("{}", variants.len() - 1);
                        code
                    };
                    out.wln(format!("var d_si = {};", index_of(this)));
                    out.wln(format!("var d_oi = {};", index_of(&other)));
                    out.wln(code!(
                        "if (d_si != d_oi) return ",
                        wrap_some(code!(
                            "d_si < d_oi ? ",
                            ordering_value("Less"),
                            " : ",
                            ordering_value("Greater")
                        )),
                        ";"
                    ));
                }
                for v in &variants {
                    let mut body = Code::new();
                    for (_, ty, s, o) in &v.fields {
                        body.open_brace();
                        body.wln(code!(
                            "var d_c = ",
                            call(ty, vec![s.as_str().into(), o.as_str().into()]),
                            ";"
                        ));
                        body.wln(format!("if (!{is_equal}) return d_c;"));
                        body.close_brace();
                    }
                    body.wln(code!("return ", wrap_some(ordering_value("Equal")), ";"));
                    match (&v.self_pat, &v.other_pat) {
                        (Some(s), Some(o)) => {
                            out.wln(code!("if (", this, " is ", s, " && ", other, " is ", o, ")"));
                            out.open_brace();
                            out.w(body);
                            out.close_brace();
                        }
                        _ => {
                            out.w(body);
                        }
                    }
                }
                if is_enum {
                    out.wln(unreachable);
                }
            }
            DeriveKind::Default => {
                let variant = if is_enum {
                    let Some(v) = variants.iter().find(|v| match v.def {
                        ConstructableDef::EnumVariant(v) => has_default_attr(v, db),
                        ConstructableDef::Struct(_) => false,
                    }) else {
                        return false;
                    };
                    v
                } else {
                    &variants[0]
                };
                let values = variant
                    .fields
                    .iter()
                    .map(|(_, ty, _, _)| call(ty, vec![]))
                    .collect::<Vec<_>>();
                out.wln(code!("return ", self.construct_code(variant, &ty_args, values), ";"));
            }
            DeriveKind::Debug => {
                let f = param_name(0);
                for v in &variants {
                    // pieces: Ok(literal) or Err(field call)
                    let mut pieces: Vec<Result<String, Code>> = vec![];
                    let push_str = |pieces: &mut Vec<Result<String, Code>>, s: &str| {
                        if let Some(Ok(last)) = pieces.last_mut() {
                            last.push_str(s);
                        } else {
                            pieces.push(Ok(s.to_string()));
                        }
                    };
                    push_str(&mut pieces, v.def.name(db).as_str());
                    let kind = v.def.kind(db);
                    match kind {
                        StructKind::Unit => {}
                        StructKind::Tuple => push_str(&mut pieces, "("),
                        StructKind::Record => push_str(&mut pieces, " { "),
                    }
                    for (fi, (field, ty, s, _)) in v.fields.iter().enumerate() {
                        if fi != 0 {
                            push_str(&mut pieces, ", ");
                        }
                        if kind == StructKind::Record {
                            push_str(&mut pieces, &format!("{}: ", field.name(db).as_str()));
                        }
                        pieces.push(Err(call(ty, vec![s.as_str().into(), f.as_str().into()])));
                    }
                    match kind {
                        StructKind::Unit => {}
                        StructKind::Tuple => push_str(&mut pieces, ")"),
                        StructKind::Record if v.fields.is_empty() => {
                            // `Name { }` is written as `Name`
                            if let Some(Ok(last)) = pieces.last_mut() {
                                last.truncate(last.len() - " { ".len());
                            }
                        }
                        StructKind::Record => push_str(&mut pieces, " }"),
                    }

                    let mut body = Code::new();
                    for piece in pieces {
                        body.wln(match piece {
                            Ok(s) => fcode!("{f}.m_WriteStr(\"{}\");", escape_cs(&s)),
                            Err(c) => code!(c, ";"),
                        });
                    }
                    if is_enum {
                        body.wln("return;");
                    }
                    match &v.self_pat {
                        Some(pat) => {
                            out.wln(code!("if (", this, " is ", pat, ")"));
                            out.open_brace();
                            out.w(body);
                            out.close_brace();
                        }
                        None => {
                            out.w(body);
                        }
                    }
                }
                if is_enum {
                    out.wln(unreachable);
                }
            }
        }

        true
    }

    fn construct_code(
        &self,
        v: &VariantFields<'db>,
        ty_args: &[Type<'db>],
        values: Vec<Code>,
    ) -> Code {
        let name = v.cs_name.as_str();
        let constructable = || Constructable::new(v.def, ty_args.to_vec());
        match v.def.kind(self.db) {
            StructKind::Unit => code!(self.cg.unit_value_cs(&constructable())),
            StructKind::Tuple => {
                code!(self.cg.constructor_cs(&constructable()), "(", join(values, ", "), ")")
            }
            StructKind::Record => {
                let inits =
                    v.fields.iter().zip(values).map(|((field, ..), value)| {
                        code!(self.field_name(field), " = (", value, ")")
                    });
                code!("new ", name, "() { ", join(inits, ", "), " }")
            }
        }
    }

    fn is_type_param_like(&self, ty: &Type<'db>) -> bool {
        let mut ty = ty.clone();
        while let Some((inner, _)) = ty.as_reference() {
            ty = inner;
        }
        ty.as_type_param(self.db).is_some() || ty.as_assoc_of_type_param(self.db).is_some()
    }

    fn variant_by_name(&self, enum_: hir::Enum, name: &str) -> hir::EnumVariant {
        (enum_.variants(self.db).into_iter())
            .find(|v| v.name(self.db).as_str() == name)
            .unwrap_or_else(|| panic!("variant {name} not found"))
    }
}

use crate::codegen::ty::generic_types;

fn base_method_own_generics(f: hir::Function, db: &dyn HirDatabase) -> usize {
    generic_types(&hir::GenericDef::from(f).params0(db)).count()
}

fn has_default_attr(v: hir::EnumVariant, db: &dyn HirDatabase) -> bool {
    let Some(source) = v.source(db) else {
        return false;
    };
    source
        .value
        .attrs()
        .any(|attr| attr.path().is_some_and(|p| p.syntax().text() == "default"))
}
