//! `deserialize` of `#[derive(Deserialize)]` (serde_derive), written by the transpiler when the
//! input of serde is fixed to `r2cs_json` (`--serde-json`; see `fixed`), in place of serde_derive's
//! expansion, without the visitor, the identifiers and the wrappers of the expansion (which are then
//! not reached, and the tree shaking of PostProcess removes them):
//! - a struct with named fields reads the object with `r2cs_json::Deserializer::fields`, and each
//!   field with the `Deserialize` impl of its type or its `deserialize_with` function. One `flatten`
//!   field reads the entries that the other fields did not take.
//! - a tuple struct of one field reads the field (a newtype struct), of more the elements of an
//!   array (`Deserializer::elements`).
//! - an enum is externally tagged (`Deserializer::variant`), with unit and newtype variants.
//!
//! The serde attributes are read from the source. Every derive that this does not cover (another
//! attribute, an enum representation or kind of variant, type parameters, a `deserialize_with` /
//! `default` function that takes another type parameter than the deserializer and the value) is
//! reported as `r2cs_unsupported_serde_derive`, not transpiled from the expansion: that would bring
//! back the visitor and the identifiers, much larger.
//! The names are C# strings, as the keys of the object are (`r2cs_json::Name`).
//! The differences from serde_derive: the fields are read in the order of the struct, not of the
//! object (the first error is of the first field), a missing field with `deserialize_with`
//! (without `default`) is given to the function as a missing field, an unknown field is an error
//! (`deny_unknown_fields`) after those of the fields, and a duplicate field is not an error.

use crate::codegen::CodeGenerator;
use crate::codegen::constructable::{Constructable, ConstructableDef};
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

/// How a variant is read.
struct VariantPlan {
    variant: hir::EnumVariant,
    /// The names: that of the variant, then the aliases. Empty if skipped.
    names: Vec<String>,
    /// A newtype variant (else a unit variant).
    newtype: bool,
}

enum Shape {
    Named { fields: Vec<FieldPlan>, deny_unknown: bool },
    /// A struct of one field, read as the field (serde's newtype struct).
    Newtype { with: Option<hir::Function> },
    /// A tuple struct of more than one field, read from an array.
    Tuple,
    /// An externally tagged enum. `other` is the variant of the unknown names.
    Enum { variants: Vec<VariantPlan>, other: Option<u32> },
}

type Unsupported = String;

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

/// The variant name under `rename_all` (serde_derive's `RenameRule::apply_to_variant`).
fn rename_variant(rule: &str, variant: &str) -> Option<String> {
    let snake = || {
        let mut out = String::new();
        for (i, c) in variant.char_indices() {
            if i > 0 && c.is_uppercase() {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        }
        out
    };
    Some(match rule {
        "PascalCase" => variant.to_string(),
        "lowercase" => variant.to_ascii_lowercase(),
        "UPPERCASE" => variant.to_ascii_uppercase(),
        "camelCase" => {
            let mut chars = variant.chars();
            chars.next().map(|c| c.to_lowercase().chain(chars).collect()).unwrap_or_default()
        }
        "snake_case" => snake(),
        "SCREAMING_SNAKE_CASE" => snake().to_ascii_uppercase(),
        "kebab-case" => snake().replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => snake().to_ascii_uppercase().replace('_', "-"),
        _ => return None,
    })
}

/// The ADT of the impl, if it is that of `#[derive(Deserialize)]` of serde_derive (not an impl in
/// the expansion, of `__Field` or `__DeserializeWith`).
fn derived_adt(impl_: hir::Impl, db: &dyn HirDatabase) -> Option<hir::Adt> {
    let trait_ = impl_.trait_(db)?;
    if trait_.name(db).as_str() != "Deserialize"
        || trait_.krate(db).display_name(db).is_none_or(|n| n.as_str() != "serde_core")
    {
        return None;
    }
    let source = hir::HasSource::source(impl_, db)?;
    if ra_internal::derive_macro_crate_name(db, source.file_id).is_none_or(|n| n != "serde_derive") {
        return None;
    }
    let adt = impl_.self_ty(db).as_adt()?;
    let adt_source = match adt {
        hir::Adt::Struct(s) => hir::HasSource::source(s, db)?.file_id,
        hir::Adt::Enum(e) => hir::HasSource::source(e, db)?.file_id,
        hir::Adt::Union(u) => hir::HasSource::source(u, db)?.file_id,
    };
    (!ra_internal::is_derive_macro_file(db, adt_source)).then_some(adt)
}

/// The items of the `#[serde(..)]` attributes, or the error for a form that is not `key` or
/// `key = "value"`.
fn items_of(attrs: impl Iterator<Item = ast::Attr>, of: &str) -> Result<Vec<(String, Option<String>)>, Unsupported> {
    serde_items(attrs).ok_or_else(|| format!("a `#[serde(..)]` of {of} that is not `key` or `key = \"value\"`"))
}

fn unsupported_attr(key: &str, value: &Option<String>, of: &str) -> Unsupported {
    match value {
        Some(value) => format!("`#[serde({key} = \"{value}\")]` of {of}"),
        None => format!("`#[serde({key})]` of {of}"),
    }
}

/// Whether the item of a field is one of the serialization, which does not change the reading.
fn is_serialization_item(key: &str, value: &Option<String>) -> bool {
    matches!((key, value), ("skip_serializing", None) | ("skip_serializing_if" | "serialize_with", Some(_)))
}

impl<'db> CodeGenerator<'db> {
    /// The plan of `deserialize` of `#[derive(Deserialize)]`, if the transpiler writes it (see the
    /// module documentation): None if the function is not one, the error if it is not covered.
    /// Whether the impl is of `#[derive(Deserialize)]`, which is written (or reported) here.
    pub(crate) fn is_derived_deserialize(&self, impl_: hir::Impl) -> bool {
        (impl_.items(self.db).into_iter())
            .filter_map(|item| item.as_function())
            .any(|f| self.derived_plan(f, impl_).is_some())
    }

    fn derived_plan(&self, f: hir::Function, impl_: hir::Impl) -> Option<(hir::Adt, Result<Shape, Unsupported>)> {
        let db = self.db;
        if f.name(db).as_str() != "deserialize" || self.fixed_type_of_trait(impl_.trait_(db)?).is_some() {
            return None;
        }
        // only with the deserializer fixed: `deserialize` takes r2cs_json's
        self.fixed_input_deserializer()?;
        let adt = derived_adt(impl_, db)?;
        let plan = if !hir::GenericDef::from(adt).type_or_const_params(db).is_empty() {
            Err("a type with type parameters".to_string())
        } else {
            match adt {
                hir::Adt::Struct(s) => self.struct_plan(s),
                hir::Adt::Enum(e) => self.enum_plan(e),
                hir::Adt::Union(_) => Err("a union".to_string()),
            }
        };
        Some((adt, plan))
    }

    fn struct_plan(&self, s: hir::Struct) -> Result<Shape, Unsupported> {
        let db = self.db;
        let sema = hir::Semantics::new_dyn(db);
        let source = sema.source(s).ok_or("a struct without source")?;
        let mut rename_all = None;
        let mut deny_unknown = false;
        for (key, value) in items_of(source.value.attrs(), "the struct")? {
            match (key.as_str(), &value) {
                ("rename_all", Some(value)) => rename_all = Some(value.clone()),
                ("deny_unknown_fields", None) => deny_unknown = true,
                // the name is not in the errors, and `into` is of the serialization
                ("rename" | "into", Some(_)) => {}
                _ => return Err(unsupported_attr(&key, &value, "a struct")),
            }
        }
        let scope = sema.scope(source.value.syntax()).ok_or("a struct without scope")?;
        // a function of a module (a function in a body is not found from a struct that a macro
        // declared in it: then the name is looked up in the module of the struct)
        let resolve_fn = |path: &str, ty: &hir::Type<'db>| -> Result<hir::Function, Unsupported> {
            let found = match scope.speculative_resolve(&syntax::ast::make::path_from_text(path)) {
                Some(hir::PathResolution::Def(hir::ModuleDef::Function(f))) => Some(f),
                Some(_) => None,
                None => (s.module(db).declarations(db).into_iter()).find_map(|def| match def {
                    hir::ModuleDef::Function(f) if f.name(db).as_str() == path => Some(f),
                    _ => None,
                }),
            };
            let found = found
                .filter(|f| matches!(f.container(db), hir::ItemContainer::Module(_)))
                .ok_or_else(|| format!("`{path}`, not found as a function of a module"))?;
            // it takes the field type for its type parameter of the value
            match self.generic_function_cs(found, ty) {
                Some(_) => Ok(found),
                None => Err(format!("`{path}`, with a type parameter of another than the deserializer and the value")),
            }
        };
        let default_trait = || match scope.speculative_resolve(&syntax::ast::make::path_from_text("::core::default::Default")) {
            Some(hir::PathResolution::Def(hir::ModuleDef::Trait(t))) => Ok(t),
            _ => Err("`Default`, not found".to_string()),
        };
        let fields = s.fields(db);
        if s.kind(db) == hir::StructKind::Tuple {
            if rename_all.is_some() || deny_unknown {
                return Err("`rename_all` or `deny_unknown_fields` of a tuple struct".to_string());
            }
            let mut with = None;
            for &field in &fields {
                let source = sema.source(field).ok_or("a field without source")?;
                let hir::FieldSource::Pos(field_source) = source.value else { return Err("a tuple field".to_string()) };
                for (key, value) in items_of(field_source.attrs(), "a field")? {
                    match (key.as_str(), &value) {
                        _ if is_serialization_item(&key, &value) => {}
                        ("deserialize_with", Some(path)) if fields.len() == 1 => with = Some(resolve_fn(path, &field.ty(db))?),
                        ("with", Some(path)) if fields.len() == 1 => {
                            with = Some(resolve_fn(&format!("{path}::deserialize"), &field.ty(db))?)
                        }
                        _ => return Err(unsupported_attr(&key, &value, "a field of a tuple struct")),
                    }
                }
            }
            return Ok(match fields.len() {
                1 => Shape::Newtype { with },
                _ => Shape::Tuple,
            });
        }
        if s.kind(db) != hir::StructKind::Record {
            return Err("a unit struct".to_string());
        }
        let mut plans = Vec::new();
        for field in fields {
            // not read: a `flatten` field gets the value
            if crate::codegen::item_exclusion::is_skipped_field(field, db) {
                continue;
            }
            let source = sema.source(field).ok_or("a field without source")?;
            let hir::FieldSource::Named(field_source) = source.value else { return Err("a named field".to_string()) };
            let field_name = field.name(db).as_str().to_string();
            let mut names = vec![match &rename_all {
                Some(rule) => rename_field(rule, &field_name).ok_or_else(|| format!("`rename_all = \"{rule}\"`"))?,
                None => field_name,
            }];
            let ty = field.ty(db);
            let (mut with, mut default, mut skip, mut flatten) = (None, None, false, false);
            for (key, value) in items_of(field_source.attrs(), "a field")? {
                match (key.as_str(), &value) {
                    _ if is_serialization_item(&key, &value) => {}
                    ("rename", Some(value)) => names[0] = value.clone(),
                    ("alias", Some(value)) => names.push(value.clone()),
                    ("default", None) => default = Some(DefaultValue::Trait(default_trait()?)),
                    ("default", Some(path)) => default = Some(DefaultValue::Function(resolve_fn(path, &ty)?)),
                    ("deserialize_with", Some(path)) => with = Some(resolve_fn(path, &ty)?),
                    ("with", Some(path)) => with = Some(resolve_fn(&format!("{path}::deserialize"), &ty)?),
                    ("skip" | "skip_deserializing", None) => skip = true,
                    ("flatten", None) => flatten = true,
                    _ => return Err(unsupported_attr(&key, &value, "a field")),
                }
            }
            if skip {
                names.clear();
                default.get_or_insert(DefaultValue::Trait(default_trait()?));
            }
            plans.push(FieldPlan { field, names, with, default, flatten });
        }
        // one flatten field, without the other attributes (the others are read first)
        let flatten = plans.iter().filter(|plan| plan.flatten).collect::<Vec<_>>();
        if flatten.len() > 1 {
            return Err("more than one `flatten` field".to_string());
        }
        if (flatten.first()).is_some_and(|plan| plan.with.is_some() || plan.default.is_some() || deny_unknown) {
            return Err("a `flatten` field with `default` or `deserialize_with`, or with `deny_unknown_fields`".to_string());
        }
        Ok(Shape::Named { fields: plans, deny_unknown })
    }

    fn enum_plan(&self, e: hir::Enum) -> Result<Shape, Unsupported> {
        let db = self.db;
        let sema = hir::Semantics::new_dyn(db);
        let source = sema.source(e).ok_or("an enum without source")?;
        let mut rename_all = None;
        for (key, value) in items_of(source.value.attrs(), "the enum")? {
            match (key.as_str(), &value) {
                // the name is not in the errors of an externally tagged enum
                ("rename", Some(_)) | ("into", Some(_)) => {}
                ("rename_all", Some(value)) => rename_all = Some(value.clone()),
                _ => return Err(unsupported_attr(&key, &value, "an enum")),
            }
        }
        let mut variants = Vec::new();
        let mut other = None;
        for (index, variant) in e.variants(db).into_iter().enumerate() {
            let variant_source = sema.source(variant).ok_or("a variant without source")?;
            let variant_name = variant.name(db).as_str().to_string();
            let mut names = vec![match &rename_all {
                Some(rule) => rename_variant(rule, &variant_name).ok_or_else(|| format!("`rename_all = \"{rule}\"`"))?,
                None => variant_name,
            }];
            let mut skip = false;
            for (key, value) in items_of(variant_source.value.attrs(), "a variant")? {
                match (key.as_str(), &value) {
                    ("rename", Some(value)) => names[0] = value.clone(),
                    ("alias", Some(value)) => names.push(value.clone()),
                    ("skip" | "skip_deserializing", None) => skip = true,
                    ("other", None) => other = Some(index as u32),
                    ("skip_serializing", None) | ("serialize_with", Some(_)) => {}
                    _ => return Err(unsupported_attr(&key, &value, "a variant")),
                }
            }
            let fields = variant.fields(db);
            let newtype = match variant.kind(db) {
                hir::StructKind::Unit => false,
                hir::StructKind::Tuple if fields.len() == 1 => true,
                _ => return Err("a tuple variant of more than one field, or a struct variant".to_string()),
            };
            if newtype {
                let Some(ast::FieldList::TupleFieldList(list)) = variant_source.value.field_list() else {
                    return Err("a newtype variant".to_string());
                };
                for field in list.fields() {
                    if let Some((key, value)) = items_of(field.attrs(), "a field")?.into_iter().find(|(k, v)| !is_serialization_item(k, v)) {
                        return Err(unsupported_attr(&key, &value, "a field of a variant"));
                    }
                }
                if other == Some(index as u32) {
                    return Err("`other` of a newtype variant".to_string());
                }
            }
            if skip {
                names.clear();
            }
            variants.push(VariantPlan { variant, names, newtype });
        }
        Ok(Shape::Enum { variants, other })
    }

    /// The C# path of a function of a module with its type arguments: the deserializer for a type
    /// parameter fixed to it, the type of the value for the type parameter that the function returns
    /// (`T` of `fn f<D, T>(de: D) -> Result<T, D::Error>` or `fn g<T>() -> T`). None if it has
    /// another type parameter.
    fn generic_function_cs(
        &self,
        f: hir::Function,
        value: &hir::Type<'db>,
    ) -> Option<(String, Vec<String>)> {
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
        let path = if args.is_empty() { path } else { format!("{path}<{}>", args.join(", ")) };
        Some((path, self.delegate_args(&sources)))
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

    /// Emits `deserialize` of `#[derive(Deserialize)]`, if the transpiler writes it (see the module
    /// documentation), or reports it as unsupported.
    pub fn try_emit_derived_deserialize(
        &self,
        out: &mut Code,
        f: hir::Function,
        impl_: hir::Impl,
        cs_type: super::decl::CsFunctionType,
    ) -> bool {
        let db = self.db;
        let Some((adt, plan)) = self.derived_plan(f, impl_) else { return false };
        let Some(deserialize) = impl_.trait_(db) else { return false };
        let shape = match plan {
            Ok(shape) => shape,
            Err(reason) => {
                let location = match adt {
                    hir::Adt::Struct(s) => hir::HasSource::source(s, db).map(|s| s.map(|n| n.syntax().text_range())),
                    hir::Adt::Enum(e) => hir::HasSource::source(e, db).map(|s| s.map(|n| n.syntax().text_range())),
                    hir::Adt::Union(u) => hir::HasSource::source(u, db).map(|s| s.map(|n| n.syntax().text_range())),
                };
                let location = match location {
                    Some(range) => self.eir_sem.location(&range),
                    None => adt.name(db).as_str().to_string(),
                };
                crate::codegen::diagnostics::error(
                    "r2cs_unsupported_serde_derive",
                    format!("`#[derive(Deserialize)]` of {} with --serde-json: {reason}", adt.name(db).as_str()),
                    location,
                );
                self.emit_function_signature(out, f, "", cs_type, None);
                out.wln("");
                out.indent();
                out.wln("=> throw r2cs_unsupported_serde_derive;");
                out.dedent();
                out.blank_line();
                return true;
            }
        };
        let self_cs = self.rust_type_to_cs(&adt.ty(db));
        let [deserializer] = self.param_names_cs(f).try_into().unwrap_or_else(|_| panic!("deserialize takes one parameter"));
        let read = |ty: &hir::Type<'db>, with: Option<hir::Function>, value: &str| match with {
            Some(with) => {
                let (path, delegates) = self.generic_function_cs(with, ty).unwrap();
                let args = std::iter::once(value.to_string()).chain(delegates).collect::<Vec<_>>();
                Self::delegate_call(&path, &args)
            }
            None => {
                let goal = WitnessGoal::new(deserialize, vec![ty.clone()]);
                let (path, delegates) = self.delegate_callee(self.witness_cs(&goal));
                let args = std::iter::once(value.to_string()).chain(delegates).collect::<Vec<_>>();
                Self::delegate_call(&path, &args)
            }
        };
        let literal = |name: &str| format!("\"{}\"", crate::codegen::body::escape_cs(name));
        match shape {
            Shape::Newtype { with } => {
                let hir::Adt::Struct(s) = adt else { unreachable!() };
                let field = s.fields(db)[0];
                self.emit_function_signature(out, f, "", cs_type, None);
                out.wln("");
                out.open_brace();
                out.wln(format!(
                    "var l_v = {};",
                    read(&field.ty(db), with, &deserializer)
                ));
                out.wln(format!("return {self_cs}.ctor(l_v);"));
                out.close_brace();
            }
            Shape::Tuple => {
                let hir::Adt::Struct(s) = adt else { unreachable!() };
                let fields = s.fields(db);
                self.emit_function_signature(out, f, "", cs_type, None);
                out.wln("");
                out.open_brace();
                out.wln(format!(
                    "var l_elements = {deserializer}.m_Elements(({}){});",
                    if self.int_sizes { "int" } else { "nuint" },
                    fields.len()
                ));
                let mut args = Vec::new();
                for (i, field) in fields.iter().enumerate() {
                    out.wln(format!(
                        "var l_v{i} = {};",
                        read(&field.ty(db), None, "l_elements.m_Next()")
                    ));
                    args.push(format!("l_v{i}"));
                }
                out.wln(format!("return {self_cs}.ctor({});", args.join(", ")));
                out.close_brace();
            }
            Shape::Enum { variants, other } => {
                self.emit_function_signature(out, f, "", cs_type, None);
                out.wln("");
                out.open_brace();
                out.wln(format!(
                    "var l_variant = {deserializer}.m_Variant();"
                ));
                out.wln("switch (l_variant.m_Name())");
                let mut seen = std::collections::HashSet::new();
                out.open_brace();
                for (i, plan) in variants.iter().enumerate() {
                    // a skipped variant is not read, but is `other`
                    if plan.names.is_empty() && other != Some(i as u32) {
                        continue;
                    }
                    let name = self.constructable_name_cs(&Constructable::new(ConstructableDef::EnumVariant(plan.variant), vec![]));
                    for name in plan.names.iter().filter(|name| seen.insert(name.as_str())) {
                        out.wln(format!("case {}:", literal(name)));
                    }
                    if other == Some(i as u32) {
                        out.wln("default:");
                    }
                    out.open_brace();
                    if plan.newtype {
                        out.wln(format!("var l_d = l_variant.m_Value();"));
                        out.wln(format!(
                            "var l_v = {};",
                            read(&plan.variant.fields(db)[0].ty(db), None, "l_d")
                        ));
                        out.wln(format!("return {name}.ctor(l_v);"));
                    } else {
                        out.wln(format!("l_variant.m_Unit();"));
                        if super::item_exclusion::is_cs_enum(plan.variant.parent_enum(db).into(), db) {
                            out.wln(format!("return {name};"));
                        } else {
                            out.wln(format!("return {name}.instance;"));
                        }
                    }
                    out.close_brace();
                }
                if other.is_none() {
                    out.wln("default:");
                    out.indent();
                    out.wln(format!("throw l_variant.m_Unknown();"));
                    out.dedent();
                }
                out.close_brace();
                out.close_brace();
            }
            Shape::Named { fields, deny_unknown } => {
                let hir::Adt::Struct(_) = adt else { unreachable!() };
                self.emit_function_signature(out, f, "", cs_type, None);
                out.wln("");
                out.open_brace();
                out.wln(format!(
                    "var l_fields = {deserializer}.m_Fields();"
                ));
                let mut inits = Vec::new();
                let order = (fields.iter().enumerate()).filter(|(_, plan)| !plan.flatten).chain(fields.iter().enumerate().filter(|(_, plan)| plan.flatten));
                for (i, plan) in order {
                    let ty = plan.field.ty(db);
                    let ty_cs = self.rust_type_to_cs(&ty);
                    let default = plan.default.as_ref().map(|default| match default {
                        DefaultValue::Trait(trait_) => {
                            format!("default({}).m_Default()", self.witness_cs(&WitnessGoal::new(*trait_, vec![ty.clone()])))
                        }
                        DefaultValue::Function(f) => {
                            let (path, delegates) = self.generic_function_cs(*f, &ty).unwrap();
                            format!("{path}({})", delegates.join(", "))
                        }
                    });
                    let name = plan.names.first().map(|name| literal(name)).unwrap_or_default();
                    for alias in plan.names.iter().skip(1) {
                        out.wln(format!("l_fields.m_Alias({name}, {});", literal(alias)));
                    }
                    let value = match plan.flatten {
                        true => read(&ty, None, "l_fields.m_Rest()"),
                        false => read(&ty, plan.with, &format!("l_fields.m_Value({name})")),
                    };
                    // a missing field reads as `None`, which is the default of an `Option`,
                    // and of the functions with `r2cs_null_is_default`: read it without asking
                    // whether the object has it
                    let missing_is_default = matches!(plan.default, Some(DefaultValue::Trait(_)))
                        && match plan.with {
                            Some(with) => crate::codegen::item_exclusion::has_attr(with, "r2cs_null_is_default", db),
                            None => ty.as_adt().is_some_and(|adt| {
                                adt.name(db).as_str() == "Option"
                                    && (adt.module(db).krate(db).display_name(db))
                                        .is_some_and(|name| matches!(name.crate_name().as_str(), "core" | "excore"))
                            }),
                        };
                    match default {
                        _ if missing_is_default && !plan.names.is_empty() => {
                            out.wln(format!("var l_v{i} = {value};"));
                        }
                        _ if plan.flatten || (!plan.names.is_empty() && plan.default.is_none()) => {
                            out.wln(format!("var l_v{i} = {value};"));
                        }
                        Some(default) if plan.names.is_empty() => {
                            out.wln(format!("var l_v{i} = {default};"));
                        }
                        Some(default) => {
                            // the usual one: one call with the witnesses
                            let helper = match (plan.default.as_ref(), plan.with) {
                                (Some(DefaultValue::Trait(trait_)), None) => {
                                    let deserialize = self.witness_cs(&WitnessGoal::new(deserialize, vec![ty.clone()]));
                                    let default = self.witness_cs(&WitnessGoal::new(*trait_, vec![ty.clone()]));
                                    Some(format!("l_fields.m_ValueOrDefault<{ty_cs}, {default}>({name}, {deserialize})"))
                                }
                                _ => None,
                            };
                            out.wln(format!("{ty_cs} l_v{i};"));
                            let read_it = match helper {
                                Some(helper) => format!("l_v{i} = {helper};"),
                                None => format!(
                                    "if (!l_fields.m_Contains({name})) l_v{i} = {default}; else l_v{i} = {value};"
                                ),
                            };
                            // see `Deserializer::lenient` of r2cs_json
                            if crate::codegen::item_exclusion::has_attr(adt, "r2cs_lenient_defaults", db) {
                                out.wln(format!(
                                    "try {{ {read_it} }} catch (Anatawa12.SimpleJson.JsonException) when ({deserializer}.f_lenient) {{ l_v{i} = {default}; }}"
                                ));
                            } else {
                                out.wln(read_it);
                            }
                        }
                        None => unreachable!(),
                    }
                    inits.push(format!("{} = l_v{i}", self.field_name(&plan.field)));
                }
                if deny_unknown {
                    out.wln(format!("l_fields.m_DenyUnknown();"));
                }
                out.wln(format!("return new {self_cs}() {{ {} }};", inits.join(", ")));
                out.close_brace();
            }
        }
        out.blank_line();
        true
    }
}

