//! r2cs attributes given from outside the crates, in `r2cs-attrs.toml`, for the crates whose
//! source we do not change (the dependencies from the registry).
//!
//! The file has a table for each crate, by its name (`serde_core`), with the paths of the items
//! in it and the attributes to add to each:
//!
//! ```toml
//! [serde_core]
//! "format::Buf" = ["r2cs_skip"]
//! "ser::impls::{impl Serialize for OsStr}" = ["r2cs_skip"]
//! "de::Deserialize::deserialize_in_place" = ["r2cs_native"]
//! ```
//!
//! A path is that of the definition (not a re-export), from the crate root. An impl is
//! `{impl Trait for Type}` (or `{impl Type}`), compared by the names of the types as ra shows
//! them, without the lifetimes and the parameters of the impl. A name in it can be given with its
//! path (`ffi::os_str::OsStr`), which must be the end of the path of the item. The items of an impl
//! or a trait follow it (`..::{impl Visitor for V}::visit_str`). Of the impls with the same
//! header (inherent impls with different bounds), the one that has the item is taken. A function
//! declared in the body of a function follows it (`..::{impl UnityProject}::load::fix`).
//!
//! The variants of an enum follow it (`value::Value::Null`), and the named fields of a struct
//! (`vpm_settings::AsJson::path_to_unity_exe`, for `r2cs_skip`; see `item_exclusion::is_skipped_field`). A path that ends with `*` is the items
//! in the module, the impl or the trait (of the crate for `"*"`) that the table does not name, for
//! `r2cs_skip`: only the others are transpiled.
//!
//! A path that names no item, or more than one, is an error: the transpiler lists the impls of
//! the module, as they are written here.

use crate::codegen::item_exclusion::RustPath;
use hir::db::HirDatabase;
use hir::{HasSource, HirFileId};
use ra_internal::DebugDisplay;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use syntax::ast::HasName;
use syntax::{AstNode, TextRange};

/// An item that attributes can be added to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ItemKey {
    Module(hir::Module),
    Adt(hir::Adt),
    Trait(hir::Trait),
    Function(hir::Function),
    Macro(hir::Macro),
    Impl(hir::Impl),
    Variant(hir::EnumVariant),
    Field(hir::Field),
}

#[derive(Default)]
struct Injected {
    attrs: HashMap<ItemKey, Vec<String>>,
    /// The sources of the items that are not transpiled (`r2cs_skip`, `r2cs_native`), whose
    /// cfgs on the OS are not reported.
    not_transpiled: HashSet<(HirFileId, TextRange)>,
}

static INJECTED: OnceLock<Injected> = OnceLock::new();

/// The attributes added to the item, as written in the file (`r2cs_name_override = "Name"`).
pub fn injected_attrs(key: ItemKey) -> &'static [String] {
    (INJECTED.get())
        .and_then(|injected| injected.attrs.get(&key))
        .map_or(&[], |attrs| attrs.as_slice())
}

/// Whether the node is the source of an item that is not transpiled by an added attribute.
pub fn is_not_transpiled_source(file: HirFileId, range: TextRange) -> bool {
    (INJECTED.get()).is_some_and(|injected| injected.not_transpiled.contains(&(file, range)))
}

/// Reads the files (named for the errors) and finds the items in the crates of the workspace. The
/// paths of the crates that are not in the workspace are not looked at.
///
/// A path that names no item, or more than one, is an error only in the table of the crate that is
/// transpiled (`transpiled`). The other crates are only dependencies, of the features of their
/// workspace: `serde_core`'s impls for `Rc` are behind its `rc` feature, which the workspaces of
/// exstd and of the fixtures do not enable. The paths are checked when `run-test.sh` transpiles
/// the crate itself.
pub fn load(db: &dyn HirDatabase, files: &[(String, String)], transpiled: &str) -> Result<(), Vec<String>> {
    let mut injected = Injected::default();
    let mut errors = vec![];
    for (file, text) in files {
        let table: toml::Table = match text.parse() {
            Ok(table) => table,
            Err(e) => {
                errors.push(format!("{file}: {e}"));
                continue;
            }
        };
        load_table(db, file, &table, transpiled, &mut injected, &mut errors);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    INJECTED.set(injected).map_err(|_| vec!["r2cs-attrs.toml is loaded twice".to_string()])
}

fn load_table(
    db: &dyn HirDatabase,
    file: &str,
    table: &toml::Table,
    transpiled: &str,
    injected: &mut Injected,
    errors: &mut Vec<String>,
) {
    for (crate_name, items) in table {
        let Some(items) = items.as_table() else {
            errors.push(format!("{file}: `{crate_name}` is not a table"));
            continue;
        };
        let crates = (hir::Crate::all(db).into_iter())
            .filter(|k| k.display_name(db).is_some_and(|n| n.crate_name().as_str() == crate_name))
            .collect::<Vec<_>>();
        if crates.is_empty() {
            continue;
        }
        // the items named in the table, for the `*` below, and those that they are in
        let mut named = HashSet::new();
        let mut inside = HashSet::new();
        let (rest, items): (Vec<_>, Vec<_>) =
            items.iter().partition(|(path, _)| *path == "*" || path.ends_with("::*"));
        for (path, attrs) in items {
            let Some(attrs) = attrs.as_array().and_then(|a| a.iter().map(|v| v.as_str()).collect::<Option<Vec<_>>>())
            else {
                errors.push(format!("{file}: the attributes of `{crate_name}::{path}` are not strings"));
                continue;
            };
            for attr in &attrs {
                if let Err(e) = parse_attr(attr) {
                    errors.push(format!("{file}: `{crate_name}::{path}`: {e}"));
                }
            }
            // the item in one of the crates of the name (there are several versions of some)
            let mut found = vec![];
            let mut messages = vec![];
            for &krate in &crates {
                match resolve_chain(db, krate.root_module(db), path) {
                    Ok(chain) => {
                        let (&key, outer) = chain.split_last().unwrap();
                        inside.extend(outer.iter().copied());
                        named.insert(key);
                        found.push(key);
                    }
                    Err(message) => messages.push(message),
                }
            }
            if found.is_empty() {
                if crate_name == transpiled {
                    errors.push(format!("{file}: `{crate_name}::{path}`: {}", messages.join("\n")));
                }
                continue;
            }
            let not_transpiled = attrs.iter().any(|a| matches!(*a, "r2cs_skip" | "r2cs_native"));
            for key in found {
                if not_transpiled && let Some(source) = source_of(db, key) {
                    injected.not_transpiled.insert(source);
                }
                let entry = injected.attrs.entry(key).or_default();
                entry.extend(attrs.iter().map(|a| a.to_string()));
            }
        }
        // `path::*`: the items in the module (or impl) that the table does not name, at any depth
        for (path, attrs) in rest {
            if attrs.as_array().is_none_or(|a| a.len() != 1 || a[0].as_str() != Some("r2cs_skip")) {
                errors.push(format!("{file}: `{crate_name}::{path}`: only `r2cs_skip` is for `*`"));
                continue;
            }
            for &krate in &crates {
                let root = krate.root_module(db);
                let scope = match path.strip_suffix("::*") {
                    Some(path) => resolve(db, root, path),
                    None => Ok(ItemKey::Module(root)),
                };
                match scope {
                    Ok(scope) => {
                        for key in unnamed_items(db, scope, &named, &inside) {
                            injected.not_transpiled.extend(source_of(db, key));
                            injected.attrs.entry(key).or_default().push("r2cs_skip".to_string());
                        }
                    }
                    Err(e) if crate_name == transpiled => {
                        errors.push(format!("{file}: `{crate_name}::{path}`: {e}"));
                    }
                    Err(_) => {}
                }
            }
        }
    }
}

/// The items in the module, impl or trait that are not `named`. Those that a named one is in
/// (`inside`) are not among them, but the others in them are.
fn unnamed_items(
    db: &dyn HirDatabase,
    scope: ItemKey,
    named: &HashSet<ItemKey>,
    inside: &HashSet<ItemKey>,
) -> Vec<ItemKey> {
    let functions = |items: Vec<hir::AssocItem>| -> Vec<ItemKey> {
        (items.into_iter()).filter_map(|item| item.as_function()).map(ItemKey::Function).collect()
    };
    let items = match scope {
        ItemKey::Module(module) => (module.declarations(db).into_iter())
            .filter_map(module_def_key)
            .chain(module.impl_defs(db).into_iter().map(ItemKey::Impl))
            .collect(),
        ItemKey::Impl(impl_) => functions(impl_.items(db)),
        ItemKey::Trait(trait_) => functions(trait_.items(db)),
        _ => vec![],
    };
    (items.into_iter())
        .filter(|key| !named.contains(key))
        .flat_map(|key| if inside.contains(&key) { unnamed_items(db, key, named, inside) } else { vec![key] })
        .collect()
}

fn module_def_key(def: hir::ModuleDef) -> Option<ItemKey> {
    match def {
        hir::ModuleDef::Module(m) => Some(ItemKey::Module(m)),
        hir::ModuleDef::Adt(a) => Some(ItemKey::Adt(a)),
        hir::ModuleDef::Trait(t) => Some(ItemKey::Trait(t)),
        hir::ModuleDef::Function(f) => Some(ItemKey::Function(f)),
        hir::ModuleDef::Macro(m) => Some(ItemKey::Macro(m)),
        _ => None,
    }
}

/// The attribute as the meta of an attribute in source (`r2cs_name_override = "Name"`).
pub fn parse_attr(attr: &str) -> Result<syntax::ast::Meta, String> {
    let file = syntax::SourceFile::parse(&format!("#[{attr}] fn f() {{}}"), syntax::Edition::CURRENT);
    if !file.errors().is_empty() {
        return Err(format!("`{attr}` is not an attribute"));
    }
    let meta = (file.tree().syntax().descendants())
        .find_map(syntax::ast::Attr::cast)
        .and_then(|attr| attr.meta())
        .ok_or_else(|| format!("`{attr}` is not an attribute"))?;
    if meta.path().is_none_or(|p| !p.syntax().text().to_string().starts_with("r2cs_")) {
        return Err(format!("`{attr}` is not an r2cs attribute"));
    }
    Ok(meta)
}

fn source_of(db: &dyn HirDatabase, key: ItemKey) -> Option<(HirFileId, TextRange)> {
    fn of<N: AstNode>(source: hir::InFile<N>) -> (HirFileId, TextRange) {
        (source.file_id, source.value.syntax().text_range())
    }
    Some(match key {
        ItemKey::Module(m) => {
            let source = m.declaration_source(db)?;
            of(source)
        }
        ItemKey::Adt(hir::Adt::Struct(s)) => of(s.source(db)?),
        ItemKey::Adt(hir::Adt::Enum(e)) => of(e.source(db)?),
        ItemKey::Adt(hir::Adt::Union(u)) => of(u.source(db)?),
        ItemKey::Trait(t) => of(t.source(db)?),
        ItemKey::Function(f) => of(f.source(db)?),
        ItemKey::Macro(m) => of(m.source(db)?),
        ItemKey::Impl(i) => of(i.source(db)?),
        ItemKey::Variant(v) => of(v.source(db)?),
        ItemKey::Field(f) => {
            let source = f.source(db)?;
            match source.value {
                hir::FieldSource::Named(n) => (source.file_id, n.syntax().text_range()),
                hir::FieldSource::Pos(p) => (source.file_id, p.syntax().text_range()),
            }
        }
    })
}

/// The segments of the path, split at the `::` outside `{..}`.
fn split_path(path: &str) -> Vec<&str> {
    let mut segments = vec![];
    let mut depth = 0;
    let mut start = 0;
    let bytes = path.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b':' if depth == 0 && bytes.get(i + 1) == Some(&b':') => {
                segments.push(&path[start..i]);
                i += 2;
                start = i;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    segments.push(&path[start..]);
    segments
}

enum Scope {
    Module(hir::Module),
    Impl(hir::Impl),
    Trait(hir::Trait),
    Function(hir::Function),
    Enum(hir::Enum),
    Struct(hir::Struct),
}

fn resolve(db: &dyn HirDatabase, root: hir::Module, path: &str) -> Result<ItemKey, String> {
    resolve_chain(db, root, path).map(|chain| *chain.last().unwrap())
}

/// The items of the segments of the path, the last one that it names.
fn resolve_chain(db: &dyn HirDatabase, root: hir::Module, path: &str) -> Result<Vec<ItemKey>, String> {
    let mut scope = Scope::Module(root);
    let mut chain = vec![];
    let segments = split_path(path);
    for (index, segment) in segments.iter().enumerate() {
        let segment = segment.trim();
        let member = segments.get(index + 1).map(|s| s.trim());
        let key = match scope {
            Scope::Module(module) => {
                if let Some(header) = segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                    ItemKey::Impl(resolve_impl(db, module, header, member)?)
                } else {
                    resolve_in_module(db, module, segment)?
                }
            }
            Scope::Impl(impl_) => resolve_assoc(db, impl_.items(db), segment)?,
            Scope::Trait(trait_) => resolve_assoc(db, trait_.items(db), segment)?,
            Scope::Function(function) => resolve_in_body(db, function, segment)?,
            Scope::Enum(e) => (e.variants(db).into_iter())
                .find(|v| v.name(db).as_str() == segment)
                .map(ItemKey::Variant)
                .ok_or_else(|| format!("no variant `{segment}` in `{}`", e.name(db).as_str()))?,
            Scope::Struct(s) => (s.fields(db).into_iter())
                .find(|f| s.kind(db) == hir::StructKind::Record && f.name(db).as_str() == segment)
                .map(ItemKey::Field)
                .ok_or_else(|| format!("no named field `{segment}` in `{}`", s.name(db).as_str()))?,
        };
        scope = match key {
            ItemKey::Module(m) => Scope::Module(m),
            ItemKey::Impl(i) => Scope::Impl(i),
            ItemKey::Trait(t) => Scope::Trait(t),
            ItemKey::Function(f) => Scope::Function(f),
            ItemKey::Adt(hir::Adt::Enum(e)) => Scope::Enum(e),
            ItemKey::Adt(hir::Adt::Struct(s)) => Scope::Struct(s),
            _ => Scope::Module(root), // nothing is in the others: the next segment is not found
        };
        chain.push(key);
    }
    Ok(chain)
}

fn resolve_in_module(db: &dyn HirDatabase, module: hir::Module, name: &str) -> Result<ItemKey, String> {
    let mut found = (module.declarations(db).into_iter())
        .filter(|def| def.name(db).is_some_and(|n| n.as_str() == name))
        .filter_map(module_def_key)
        .collect::<Vec<_>>();
    found.dedup();
    match found.as_slice() {
        [key] => Ok(*key),
        [] => Err(format!("no `{name}` in `{}`", module_path(db, module))),
        _ => Err(format!("more than one `{name}` in `{}`", module_path(db, module))),
    }
}

/// A function declared in the body of the function, not in a nested function
fn resolve_in_body(db: &dyn HirDatabase, function: hir::Function, name: &str) -> Result<ItemKey, String> {
    let sema = hir::Semantics::new_dyn(db);
    let not_found = || format!("no fn `{name}` in the body of `{}`", function.name(db).as_str());
    let source = sema.source(function).ok_or_else(not_found)?;
    let body = source.value.body().ok_or_else(not_found)?;
    let mut found = (body.syntax().descendants())
        .filter_map(syntax::ast::Fn::cast)
        .filter(|f| f.name().is_some_and(|n| n.text() == name))
        // declared in this function, not in a function in it
        .filter(|f| {
            (f.syntax().ancestors().skip(1))
                .find_map(syntax::ast::Fn::cast)
                .is_some_and(|outer| outer.syntax() == source.value.syntax())
        })
        .filter_map(|f| sema.to_def(&f))
        .map(ItemKey::Function)
        .collect::<Vec<_>>();
    found.dedup();
    match found.as_slice() {
        [key] => Ok(*key),
        [] => Err(not_found()),
        _ => Err(format!("more than one fn `{name}` in the body of `{}`", function.name(db).as_str())),
    }
}

fn resolve_assoc(db: &dyn HirDatabase, items: Vec<hir::AssocItem>, name: &str) -> Result<ItemKey, String> {
    (items.into_iter())
        .find_map(|item| match item {
            hir::AssocItem::Function(f) if f.name(db).as_str() == name => Some(ItemKey::Function(f)),
            _ => None,
        })
        .ok_or_else(|| format!("no fn `{name}` in the impl or trait"))
}

fn module_path(db: &dyn HirDatabase, module: hir::Module) -> String {
    module.rust_path(db).unwrap_or_else(|| "?".to_string())
}

/// The impl of `header` in `module`. If more than one impl has the header (inherent impls with
/// different bounds), the one that has the fn `member`, the next segment of the path.
fn resolve_impl(
    db: &dyn HirDatabase,
    module: hir::Module,
    header: &str,
    member: Option<&str>,
) -> Result<hir::Impl, String> {
    let Some(written) = header.strip_prefix("impl ") else {
        return Err(format!("`{{{header}}}` is not `{{impl ..}}`"));
    };
    let written = tokens(&normalize(written));
    let impls = module.impl_defs(db);
    let found = (impls.iter().copied())
        .filter(|&impl_| matches_tokens(&written, &tokens(&normalize(&impl_header(db, impl_, true)))))
        .collect::<Vec<_>>();
    let found = match member {
        Some(member) if found.len() > 1 => {
            let has_member = |impl_: &hir::Impl| resolve_assoc(db, impl_.items(db), member).is_ok();
            let with_member = found.iter().copied().filter(has_member).collect::<Vec<_>>();
            if with_member.is_empty() { found } else { with_member }
        }
        _ => found,
    };
    match found.as_slice() {
        [impl_] => Ok(*impl_),
        found => {
            let what = if found.is_empty() { "no impl" } else { "more than one impl" };
            let candidates = (if found.is_empty() { &impls } else { found }).iter();
            let candidates = candidates.map(|&impl_| format!("    {{impl {}}}", impl_header(db, impl_, false)));
            Err(format!(
                "{what} `{{{header}}}` in `{}`; the impls there:\n{}",
                module_path(db, module),
                candidates.collect::<Vec<_>>().join("\n")
            ))
        }
    }
}

/// `Trait<Args> for Type` (or `Type`), with the paths of the items if `paths`.
fn impl_header(db: &dyn HirDatabase, impl_: hir::Impl, paths: bool) -> String {
    let root = impl_.module(db).krate(db).root_module(db);
    let show = |ty: &hir::Type<'_>| {
        (paths.then(|| ra_internal::display_source_code_in(ty, db, root)).flatten())
            .unwrap_or_else(|| ty.debug_display(db).to_string())
    };
    let self_ty = show(&impl_.self_ty(db));
    let Some(trait_ref) = impl_.trait_ref(db) else {
        return self_ty;
    };
    let trait_ = trait_ref.trait_();
    let name = if paths {
        trait_.rust_path(db).unwrap_or_else(|| trait_.name(db).as_str().to_string())
    } else {
        trait_.name(db).as_str().to_string()
    };
    let args = (1..).map_while(|i| trait_ref.get_type_argument(i)).map(|ty| show(&ty)).collect::<Vec<_>>();
    if args.is_empty() {
        format!("{name} for {self_ty}")
    } else {
        format!("{name}<{}> for {self_ty}", args.join(", "))
    }
}

/// Without the lifetimes (`Visitor<'de>` is `Visitor`, `&'a T` is `&T`).
fn normalize(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            while chars.peek().is_some_and(|c| c.is_alphanumeric() || *c == '_') {
                chars.next();
            }
            // the comma after the lifetime, if any
            while chars.peek().is_some_and(|c| c.is_whitespace()) {
                chars.next();
            }
            if chars.peek() == Some(&',') {
                chars.next();
            }
            continue;
        }
        out.push(c);
    }
    out
}

#[derive(Debug, PartialEq)]
enum Token {
    Path(Vec<String>),
    Punct(char),
}

fn tokens(text: &str) -> Vec<Token> {
    let mut tokens = vec![];
    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_alphanumeric() || c == '_' {
            let mut segments = vec![];
            loop {
                let mut segment = String::new();
                while chars.peek().is_some_and(|c| c.is_alphanumeric() || *c == '_') {
                    segment.push(chars.next().unwrap());
                }
                segments.push(segment);
                let mut lookahead = chars.clone();
                if lookahead.next() == Some(':') && lookahead.next() == Some(':') {
                    chars.next();
                    chars.next();
                } else {
                    break;
                }
            }
            tokens.push(Token::Path(segments));
        } else {
            if !c.is_whitespace() {
                tokens.push(Token::Punct(c));
            }
            chars.next();
        }
    }
    // what is left of the lists of lifetimes: `<>`, and the comma before `>`
    let mut cleaned: Vec<Token> = vec![];
    for token in tokens {
        if token == Token::Punct('>') {
            if cleaned.last() == Some(&Token::Punct(',')) {
                cleaned.pop();
            }
            if cleaned.last() == Some(&Token::Punct('<')) {
                cleaned.pop();
                continue;
            }
        }
        cleaned.push(token);
    }
    cleaned
}

/// Whether the written header is the impl's: the same tokens, where each written path is the end
/// of the impl's (`OsStr` and `ffi::OsStr` are `std::ffi::OsStr`).
fn matches_tokens(written: &[Token], actual: &[Token]) -> bool {
    written.len() == actual.len()
        && written.iter().zip(actual).all(|(w, a)| match (w, a) {
            (Token::Path(w), Token::Path(a)) => a.ends_with(w),
            (w, a) => w == a,
        })
}

/// Whether an injected attribute is `name` (`r2cs_fixed = ".."`), cached for the first name asked.
pub fn has_injected_attr_named(name: &str) -> bool {
    static CACHE: OnceLock<(String, bool)> = OnceLock::new();
    let (cached_name, has) = CACHE.get_or_init(|| {
        let has = INJECTED.get().is_some_and(|injected| {
            (injected.attrs.values().flatten())
                .any(|attr| attr.trim_start().strip_prefix(name).is_some_and(|rest| rest.trim_start().starts_with(['=', '('])))
        });
        (name.to_string(), has)
    });
    assert_eq!(cached_name, name, "has_injected_attr_named caches one name");
    *has
}

/// The item at the path, from the name of its crate (`r2cs_json::Deserializer`).
pub fn resolve_path(db: &dyn HirDatabase, path: &str) -> Result<ItemKey, String> {
    let (krate, rest) = path.split_once("::").ok_or_else(|| format!("`{path}` has no crate"))?;
    let krate = (hir::Crate::all(db).into_iter())
        .find(|c| c.display_name(db).is_some_and(|n| n.crate_name().as_str() == krate))
        .ok_or_else(|| format!("no crate `{krate}`"))?;
    resolve(db, krate.root_module(db), rest)
}
