//! `deserialize` of `#[derive(Deserialize)]` of a struct, written by the transpiler when the input
//! of serde is fixed to `r2cs_json` (`--serde-json`; see `fixed`), in place of serde_derive's
//! expansion: it reads the object with `r2cs_json::Deserializer::fields` and each field with the
//! `Deserialize` impl of its type, without the visitor, the identifiers and the wrappers of the
//! expansion (which are then not reached, and the tree shaking of PostProcess removes them).
//!
//! The serde attributes are read from the source. A struct with an attribute that is not here
//! (a container `default`, `rename(deserialize = ..)`, more than one `flatten`, ..), with type
//! parameters, or with a `deserialize_with` / `default` function that takes another type parameter
//! than the deserializer and the value keeps the expansion. One `flatten` field reads the entries
//! that the other fields did not take.
//! The differences from serde_derive: the fields are read in the order of the struct, not of the
//! object (the first error is of the first field), a missing field with `deserialize_with`
//! (without `default`) is given to the function as a missing field, and a duplicate field is an
//! error of the deserializer of the field (a `deserialize_with` function that ignores errors
//! ignores it too).

use crate::codegen::CodeGenerator;
use crate::codegen::output::Code;
use crate::codegen::witness::WitnessGoal;
use hir::db::HirDatabase;
use hir::{HasContainer, HasCrate};
use crate::codegen::simple_extensions::*;
use syntax::ast::{self, AstNode, HasAttrs};

/// How a field is read.
struct FieldPlan {
    field: hir::Field,
    /// The names in the object: the name of the field, then the aliases. Empty if skipped.
    names: Vec<String>,
    /// The function that reads it (`deserialize_with`, `with`), not `Deserialize` of the type.
    with: Option<hir::Function>,
    /// The value of a missing field (`default`), or of a skipped one.
    default: Option<DefaultValue>,
    /// `flatten`: read from the entries that the other fields did not take.
    flatten: bool,
}

enum DefaultValue {
    /// `Default::default()` of the type of the field.
    Trait(hir::Trait),
    /// The function of `default = "path"`.
    Function(hir::Function),
}

enum Shape {
    Named { name: String, fields: Vec<FieldPlan>, deny_unknown: bool },
    /// A struct of one field, read as the field (serde's newtype struct).
    Newtype,
}

/// The `key` or `key = "value"` items of the `#[serde(..)]` attributes, or None if one is of
/// another form (`rename(deserialize = "..")`).
fn serde_items(attrs: impl Iterator<Item = ast::Attr>) -> Option<Vec<(String, Option<String>)>> {
    let mut items = Vec::new();
    for attr in attrs {
        let Some(ast::Meta::TokenTreeMeta(meta)) = attr.meta() else { continue };
        if meta.path().is_none_or(|p| p.syntax().text() != "serde") {
            continue;
        }
        let tree = meta.token_tree()?;
        let text = tree.syntax().text().to_string();
        let inner = text.strip_prefix('(')?.strip_suffix(')')?;
        for item in split_items(inner) {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            match item.split_once('=') {
                Some((key, value)) => {
                    let value = value.trim();
                    let value = value.strip_prefix('"')?.strip_suffix('"')?;
                    if value.contains('\\') {
                        return None;
                    }
                    items.push((key.trim().to_string(), Some(value.to_string())));
                }
                None if item.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
                    items.push((item.to_string(), None))
                }
                None => return None,
            }
        }
    }
    Some(items)
}

/// The items separated by the commas out of strings and parentheses.
fn split_items(text: &str) -> Vec<&str> {
    let (mut items, mut start, mut depth, mut in_string, mut escaped) = (Vec::new(), 0, 0, false, false);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '(' | '[' if !in_string => depth += 1,
            ')' | ']' if !in_string => depth -= 1,
            ',' if !in_string && depth == 0 => {
                items.push(&text[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    items.push(&text[start..]);
    items
}

/// The name of a field under `rename_all` (serde_derive's `RenameRule::apply_to_field`), or None
/// for an unknown rule.
fn rename_field(rule: &str, field: &str) -> Option<String> {
    let pascal = || {
        let mut out = String::new();
        let mut upper = true;
        for c in field.chars() {
            if c == '_' {
                upper = true;
            } else if upper {
                out.extend(c.to_uppercase());
                upper = false;
            } else {
                out.push(c);
            }
        }
        out
    };
    Some(match rule {
        "lowercase" | "snake_case" => field.to_string(),
        "UPPERCASE" | "SCREAMING_SNAKE_CASE" => field.to_ascii_uppercase(),
        "PascalCase" => pascal(),
        "camelCase" => {
            let pascal = pascal();
            let mut chars = pascal.chars();
            chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_default()
        }
        "kebab-case" => field.replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => field.to_ascii_uppercase().replace('_', "-"),
        _ => return None,
    })
}

/// Whether the impl is that of `#[derive(Deserialize)]` of a struct.
fn derived_struct(impl_: hir::Impl, db: &dyn HirDatabase) -> Option<hir::Struct> {
    let trait_ = impl_.trait_(db)?;
    if trait_.name(db).as_str() != "Deserialize"
        || trait_.krate(db).display_name(db).is_none_or(|n| n.as_str() != "serde_core")
    {
        return None;
    }
    let source = hir::HasSource::source(impl_, db)?;
    if !ra_internal::is_derive_macro_file(db, source.file_id) {
        return None;
    }
    let hir::Adt::Struct(s) = impl_.self_ty(db).as_adt()? else { return None };
    // not a struct of the expansion (`__DeserializeWith`)
    let adt_source = hir::HasSource::source(s, db)?;
    if ra_internal::is_derive_macro_file(db, adt_source.file_id) {
        return None;
    }
    Some(s)
}

impl<'db> CodeGenerator<'db> {
    /// The plan of `deserialize` of `#[derive(Deserialize)]` of a struct, if the transpiler writes
    /// it (see the module documentation).
    fn derived_struct_plan(&self, f: hir::Function, impl_: hir::Impl) -> Option<(hir::Struct, Shape)> {
        let db = self.db;
        if f.name(db).as_str() != "deserialize" || self.fixed_type_of_trait(impl_.trait_(db)?).is_some() {
            return None;
        }
        // only with the deserializer fixed: `deserialize` takes r2cs_json's
        self.fixed_input_deserializer()?;
        let s = derived_struct(impl_, db)?;
        if !hir::GenericDef::from(hir::Adt::Struct(s)).type_or_const_params(db).is_empty() {
            return None;
        }
        let sema = hir::Semantics::new_dyn(db);
        let source = sema.source(s)?;
        let mut name = s.name(db).as_str().to_string();
        let mut rename_all = None;
        let mut deny_unknown = false;
        for (key, value) in serde_items(source.value.attrs())? {
            match (key.as_str(), value) {
                ("rename", Some(value)) => name = value,
                ("rename_all", Some(value)) => rename_all = Some(value),
                ("deny_unknown_fields", None) => deny_unknown = true,
                // of the serialization
                ("rename_all_fields" | "into", Some(_)) => {}
                _ => return None,
            }
        }
        let fields = s.fields(db);
        if s.kind(db) == hir::StructKind::Tuple {
            return (fields.len() == 1 && rename_all.is_none() && !deny_unknown).then_some((s, Shape::Newtype));
        }
        if s.kind(db) != hir::StructKind::Record {
            return None;
        }
        let scope = sema.scope(source.value.syntax())?;
        // a function of a module (a function in a body is not found from a struct that a macro
        // declared in it: then the name is looked up in the module of the struct)
        let resolve_fn = |path: &str| -> Option<hir::Function> {
            let found = match scope.speculative_resolve(&syntax::ast::make::path_from_text(path)) {
                Some(hir::PathResolution::Def(hir::ModuleDef::Function(f))) => Some(f),
                Some(_) => None,
                None => (s.module(db).declarations(db).into_iter()).find_map(|def| match def {
                    hir::ModuleDef::Function(f) if f.name(db).as_str() == path => Some(f),
                    _ => None,
                }),
            }?;
            matches!(found.container(db), hir::ItemContainer::Module(_)).then_some(found)
        };
        let default_trait = || match scope.speculative_resolve(&syntax::ast::make::path_from_text("::core::default::Default"))? {
            hir::PathResolution::Def(hir::ModuleDef::Trait(t)) => Some(t),
            _ => None,
        };
        let mut plans = Vec::new();
        for field in fields {
            let hir::FieldSource::Named(field_source) = sema.source(field)?.value else { return None };
            let field_name = field.name(db).as_str().to_string();
            let mut names = vec![match &rename_all {
                Some(rule) => rename_field(rule, &field_name)?,
                None => field_name,
            }];
            let (mut with, mut default, mut skip, mut flatten) = (None, None, false, false);
            for (key, value) in serde_items(field_source.attrs())? {
                match (key.as_str(), value) {
                    ("rename", Some(value)) => names[0] = value,
                    ("alias", Some(value)) => names.push(value),
                    ("default", None) => default = Some(DefaultValue::Trait(default_trait()?)),
                    ("default", Some(path)) => default = Some(DefaultValue::Function(resolve_fn(&path)?)),
                    ("deserialize_with", Some(path)) => with = Some(resolve_fn(&path)?),
                    ("with", Some(path)) => with = Some(resolve_fn(&format!("{path}::deserialize"))?),
                    ("skip" | "skip_deserializing", None) => skip = true,
                    ("flatten", None) => flatten = true,
                    // of the serialization
                    ("skip_serializing", None) | ("skip_serializing_if" | "serialize_with", Some(_)) => {}
                    _ => return None,
                }
            }
            if skip {
                names.clear();
                default.get_or_insert(DefaultValue::Trait(default_trait()?));
            }
            // the functions take the field type for their type parameter of the value
            let ty = field.ty(db);
            if with.is_some_and(|f| self.generic_function_cs(f, &ty).is_none())
                || matches!(default, Some(DefaultValue::Function(f)) if self.generic_function_cs(f, &ty).is_none())
            {
                return None;
            }
            plans.push(FieldPlan { field, names, with, default, flatten });
        }
        // one flatten field, without the other attributes (the others are read first)
        let flatten = plans.iter().filter(|plan| plan.flatten).collect::<Vec<_>>();
        if flatten.len() > 1
            || (flatten.first()).is_some_and(|plan| plan.with.is_some() || plan.default.is_some() || deny_unknown)
        {
            return None;
        }
        Some((s, Shape::Named { name, fields: plans, deny_unknown }))
    }

    /// The C# path of a function of a module with its type arguments: the deserializer for a type
    /// parameter fixed to it, the type of the value for the type parameter that the function returns
    /// (`T` of `fn f<D, T>(de: D) -> Result<T, D::Error>` or `fn g<T>() -> T`). None if it has
    /// another type parameter.
    fn generic_function_cs(&self, f: hir::Function, value: &hir::Type<'db>) -> Option<String> {
        let db = self.db;
        let ret = f.ret_ty(db);
        let returned = match ret.as_adt() {
            Some(hir::Adt::Enum(e)) if e.name(db).as_str() == "Result" => ret.type_arguments().next()?,
            _ => ret,
        };
        let returned = returned.as_type_param(db);
        let deserializer = self.fixed_input_deserializer()?;
        let params = super::ty::generic_types(&hir::GenericDef::from(f).params0(db)).collect::<Vec<_>>();
        let mut instances = Vec::new();
        for param in &params {
            if self.is_fixed_param(*param) {
                instances.push(deserializer.clone());
            } else if returned == Some(*param) {
                instances.push(value.clone());
            } else {
                return None;
            }
        }
        let sources = self.generic_params_cs_sources(f.into(), &[], &instances);
        let path = format!("{}.{}", self.module_class_cs(f.module(db)), self.function_name(f));
        let args = self.map_cs_type_param_source(&sources, &instances).collect::<Vec<_>>();
        Some(if args.is_empty() { path } else { format!("{path}<{}>", args.join(", ")) })
    }

    /// r2cs_json's `Deserializer`, if serde's `Deserializer` is fixed to it.
    fn fixed_input_deserializer(&self) -> Option<hir::Type<'db>> {
        let db = self.db;
        let krate = (hir::Crate::all(db).into_iter())
            .find(|krate| krate.display_name(db).is_some_and(|n| n.as_str() == "serde_core"))?;
        let de = (krate.root_module(db).children(db)).find(|m| m.name(db).is_some_and(|n| n.as_str() == "de"))?;
        let trait_ = (de.declarations(db).into_iter()).find_map(|def| match def {
            hir::ModuleDef::Trait(t) if t.name(db).as_str() == "Deserializer" => Some(t),
            _ => None,
        })?;
        self.fixed_type_of_trait(trait_)
    }

    /// Emits `deserialize` of `#[derive(Deserialize)]` of a struct, if the transpiler writes it
    /// (see the module documentation).
    pub fn try_emit_derived_struct_deserialize(
        &self,
        out: &mut Code,
        f: hir::Function,
        impl_: hir::Impl,
        cs_type: super::decl::CsFunctionType,
    ) -> bool {
        let db = self.db;
        let Some((s, shape)) = self.derived_struct_plan(f, impl_) else { return false };
        let Some(deserialize) = impl_.trait_(db) else { return false };
        let result = self.rust_type_to_cs(&f.ret_ty(db));
        let self_cs = self.rust_type_to_cs(&hir::Adt::Struct(s).ty(db));
        let [deserializer] = self.param_names_cs(f).try_into().unwrap_or_else(|_| panic!("deserialize takes one parameter"));
        let read = |ty: &hir::Type<'db>, with: Option<hir::Function>, value: &str| match with {
            Some(with) => format!("{}({value})", self.generic_function_cs(with, ty).unwrap()),
            None => format!(
                "default({}).m_Deserialize({value})",
                self.witness_cs(&WitnessGoal::new(deserialize, vec![ty.clone()]))
            ),
        };
        let err = format!("return {result}.v_Err.ctor(l_e);");
        match shape {
            Shape::Newtype => {
                let field = s.fields(db)[0];
                self.emit_function_signature(out, f, "", cs_type, None);
                out.wln("");
                out.open_brace();
                out.wln(format!(
                    "if (!r2CsRuntime.TryHelper.Unwrap({}, out var l_v, out var l_e)) {err}",
                    read(&field.ty(db), None, &deserializer)
                ));
                out.wln(format!("return {result}.v_Ok.ctor({self_cs}.ctor(l_v));"));
                out.close_brace();
            }
            Shape::Named { name, fields, deny_unknown } => {
                for (i, plan) in fields.iter().enumerate().filter(|(_, plan)| !plan.names.is_empty() && !plan.flatten) {
                    let names = plan.names.iter().map(|n| self.string_literal(n)).collect::<Vec<_>>().join(", ");
                    out.wln(format!("private static readonly Slice<RustStr> s_names_{i} = new RustStr[] {{ {names} }};"));
                }
                if deny_unknown {
                    let all = (fields.iter().flat_map(|plan| &plan.names)).map(|n| self.string_literal(n)).collect::<Vec<_>>();
                    out.wln(format!("private static readonly Slice<RustStr> s_names = new RustStr[] {{ {} }};", all.join(", ")));
                }
                self.emit_function_signature(out, f, "", cs_type, None);
                out.wln("");
                out.open_brace();
                out.wln(format!(
                    "if (!r2CsRuntime.TryHelper.Unwrap({deserializer}.m_Fields({}), out var l_fields, out var l_e)) {err}",
                    self.string_literal(&name)
                ));
                if deny_unknown {
                    out.wln(format!("if (!r2CsRuntime.TryHelper.Unwrap(l_fields.m_DenyUnknown(s_names), out _, out l_e)) {err}"));
                }
                let mut inits = Vec::new();
                let order = (fields.iter().enumerate()).filter(|(_, plan)| !plan.flatten).chain(fields.iter().enumerate().filter(|(_, plan)| plan.flatten));
                for (i, plan) in order {
                    let ty = plan.field.ty(db);
                    let ty_cs = self.rust_type_to_cs(&ty);
                    let default = plan.default.as_ref().map(|default| match default {
                        DefaultValue::Trait(trait_) => {
                            format!("default({}).m_Default()", self.witness_cs(&WitnessGoal::new(*trait_, vec![ty.clone()])))
                        }
                        DefaultValue::Function(f) => format!("{}.{}()", self.module_class_cs(f.module(db)), self.function_name(*f)),
                    });
                    let value = match plan.flatten {
                        true => read(&ty, None, "l_fields.m_Rest()"),
                        false => read(&ty, plan.with, &format!("l_fields.m_Value(s_names_{i})")),
                    };
                    match default {
                        _ if plan.flatten || (!plan.names.is_empty() && plan.default.is_none()) => {
                            out.wln(format!("if (!r2CsRuntime.TryHelper.Unwrap({value}, out var l_v{i}, out l_e)) {err}"));
                        }
                        Some(default) if plan.names.is_empty() => {
                            out.wln(format!("var l_v{i} = {default};"));
                        }
                        Some(default) => {
                            out.wln(format!("{ty_cs} l_v{i};"));
                            out.wln(format!("if (!l_fields.m_Contains(s_names_{i})) l_v{i} = {default};"));
                            out.wln(format!("else if (!r2CsRuntime.TryHelper.Unwrap({value}, out l_v{i}, out l_e)) {err}"));
                        }
                        None => unreachable!(),
                    }
                    inits.push(format!("{} = l_v{i}", self.field_name(&plan.field)));
                }
                out.wln(format!("return {result}.v_Ok.ctor(new {self_cs}() {{ {} }});", inits.join(", ")));
                out.close_brace();
            }
        }
        out.blank_line();
        true
    }
}

