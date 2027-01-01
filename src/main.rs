use tracing_subscriber::prelude::*;

mod codegen;

use crate::codegen::output::Code;
use cfg::{CfgAtom, CfgDiff};
use hir::db::HirDatabase;
use hir::sym::as_str;
use hir::{Crate, Symbol};
use ide_db::base_db::{SourceDatabase, all_crates};
use ide_db::{FxHashMap, RootDatabase};
use load_cargo::{LoadCargoConfig, load_workspace};
use project_model::{CargoConfig, CargoFeatures, ProjectManifest, ProjectWorkspace, RustLibSource};
use vfs::{AbsPathBuf, Vfs};

fn load_workspace_from_cargo(
    path: &str,
    env: &FxHashMap<String, Option<String>>,
    serde_json: bool,
    cs_lists: bool,
    int_sizes: bool,
    default_keys: bool,
) -> (RootDatabase, Vfs, Vec<Crate>) {
    let manifest = ProjectManifest::discover_single(&AbsPathBuf::assert(path.into())).unwrap();

    let mut cargo_config = CargoConfig {
        sysroot: Some(RustLibSource::Discover),
        features: CargoFeatures::Selected {
            features: vec![],
            no_default_features: true,
        },
        ..CargoConfig::default()
    };
    // `r2cs_serde_json` without `--no-serde-json`, for the code that differs with it (the fixtures)
    let mut cfgs = vec![CfgAtom::Flag(Symbol::intern("r2cs"))];
    if serde_json {
        cfgs.push(CfgAtom::Flag(Symbol::intern("r2cs_serde_json")));
    }
    if cs_lists {
        cfgs.push(CfgAtom::Flag(Symbol::intern("r2cs_cs_lists")));
    }
    if default_keys {
        cfgs.push(CfgAtom::Flag(Symbol::intern("r2cs_default_keys")));
    }
    if int_sizes {
        cfgs.push(CfgAtom::Flag(Symbol::intern("r2cs_int_sizes")));
    }
    cargo_config.cfg_overrides.global = CfgDiff::new(cfgs, vec![]);
    let mut ws = ProjectWorkspace::load(manifest, &cargo_config, &|_| {}).unwrap();

    let load_config = LoadCargoConfig {
        load_out_dirs_from_check: true,
        with_proc_macro_server: load_cargo::ProcMacroServerChoice::Sysroot,
        prefill_caches: false,
        num_worker_threads: 10,
        proc_macro_processes: 10,
    };

    let build_scripts = ws
        .run_build_scripts(&cargo_config, &|_| {})
        .expect("error running build scripts");
    ws.set_build_scripts(build_scripts);

    let (mut db, mut vfs, _proc_macro) = load_workspace(ws, env, &load_config).unwrap();

    let crates = all_crates(&db)
        .iter()
        .map(|&k| Crate::from(k))
        .collect::<Vec<_>>();

    if let Some(core_crate) = crates.iter().find(|x| {
        x.origin(&db) == ide_db::base_db::CrateOrigin::Lang(ide_db::base_db::LangCrateOrigin::Core)
    }) {
        let file_id = (core_crate.root_module(&db).definition_source_file_id(&db))
            .file_id()
            .unwrap()
            .file_id(&db);
        let file_path = vfs.file_path(file_id);
        let mut core_contents = std::fs::read_to_string(file_path.as_path().unwrap()).unwrap();
        core_contents.push_str(
            r###"
        pub mod __r2cs_internal {
        }
        "###,
        );
        db.set_file_text(file_id, &core_contents);
        vfs.set_file_contents(file_path.clone(), Some(core_contents.clone().into_bytes()));
    } else {
        panic!("no core crate found in workspace");
    }

    (db, vfs, crates)
}

struct Args {
    manifest_path: String,
    crate_name: String,
    /// Instead of transpiling, list the impls of the trait at this path (e.g.
    /// `core::clone::Clone`) with their modules, for writing the ex crates of std.
    dump_impls: Option<String>,
    /// The r2cs attributes to add to the items of the crates (`r2cs-attrs.toml` of this repository
    /// by default; see `codegen::injected_attrs`), each `--attrs`. `r2cs-attrs.toml` next to the
    /// manifest is read too.
    attrs: Vec<String>,
    /// Fixes serde's input traits to the JSON reader of `r2cs_json` (`r2cs-attrs-json.toml` of this
    /// repository is read too, and `cfg(r2cs_serde_json)` is set; see CLAUDE.md). On unless
    /// `--no-serde-json`.
    serde_json: bool,
    /// Makes slices and `Vec` the lists of C#, which cannot take a part of themselves
    /// (`r2cs-attrs-lists.toml` of this repository is read too, and `cfg(r2cs_cs_lists)` is set;
    /// see CLAUDE.md). On unless `--no-cs-lists`.
    cs_lists: bool,
    /// The keys of the maps and sets are compared by the equality of C#, without witnesses
    /// (`r2cs-attrs-keys.toml`, `cfg(r2cs_default_keys)`). On unless `--no-default-keys`.
    default_keys: bool,
    /// Enums without fields are C# enums. On unless `--no-cs-enums`.
    cs_enums: bool,
    /// `usize` and `isize` are C#'s `int`, as the lengths of C# are, and not `nuint` / `nint`
    /// (`cfg(r2cs_int_sizes)` is set). On unless `--no-int-sizes`.
    int_sizes: bool,
}

fn parse_args() -> Result<Args, lexopt::Error> {
    use lexopt::prelude::*;

    let mut manifest_path = None;
    let mut crate_name = None;
    let mut dump_impls = None;
    let mut attrs = vec![];
    let mut serde_json = true;
    let mut cs_lists = true;
    let mut int_sizes = true;
    let mut default_keys = true;
    let mut cs_enums = true;

    let mut parser = lexopt::Parser::from_env();
    while let Some(arg) = parser.next()? {
        match arg {
            Long("manifest-path") => {
                manifest_path = Some(parser.value()?.parse()?);
            }
            Long("crate-name") => {
                crate_name = Some(parser.value()?.parse()?);
            }
            Long("dump-impls") => {
                dump_impls = Some(parser.value()?.parse()?);
            }
            Long("attrs") => {
                attrs.push(parser.value()?.parse()?);
            }
            Long("no-serde-json") => {
                serde_json = false;
            }
            Long("no-cs-lists") => {
                cs_lists = false;
            }
            Long("no-default-keys") => {
                default_keys = false;
            }
            Long("no-cs-enums") => {
                cs_enums = false;
            }
            Long("no-int-sizes") => {
                int_sizes = false;
            }
            Long("help") => {
                println!(
                    "Usage: {} --manifest-path=MANIFEST-PATH",
                    std::env::args().next().unwrap()
                );
                std::process::exit(0);
            }
            _ => return Err(arg.unexpected()),
        }
    }

    Ok(Args {
        manifest_path: manifest_path.ok_or("missing argument --manifest-path")?,
        crate_name: crate_name.ok_or("missing argument --crate-name")?,
        dump_impls,
        attrs,
        serde_json,
        cs_lists,
        int_sizes,
        default_keys,
        cs_enums,
    })
}

fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stderr)
                .pretty(),
        )
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new(
                    "rust_to_cs_compiler=debug,ra_internal=debug,warn",
                )
            }),
        )
        .init();
    std::panic::set_hook(Box::new(tracing_panic::panic_hook));

    // parse args
    let args = parse_args().unwrap();

    let manifest_path = std::path::Path::new(&args.manifest_path)
        .canonicalize()
        .unwrap();

    let (db, vfs, crates) = load_workspace_from_cargo(
        manifest_path.to_string_lossy().as_ref(),
        &FxHashMap::default(),
        args.serde_json,
        args.cs_lists,
        args.int_sizes,
        args.default_keys,
    );
    codegen::item_exclusion::CS_ENUMS.store(args.cs_enums, std::sync::atomic::Ordering::Relaxed);
    let db: &dyn HirDatabase = &db;

    // the attributes for the registry crates (this repository's), and the ones of the transpiled
    // workspace (`r2cs-attrs.toml` next to the manifest; the fixtures have them for their items)
    let mut attrs_files = args.attrs.clone();
    if attrs_files.is_empty() {
        attrs_files.push(concat!(env!("CARGO_MANIFEST_DIR"), "/r2cs-attrs.toml").into());
    }
    if args.serde_json {
        attrs_files.push(concat!(env!("CARGO_MANIFEST_DIR"), "/r2cs-attrs-json.toml").into());
    }
    if args.cs_lists {
        attrs_files.push(concat!(env!("CARGO_MANIFEST_DIR"), "/r2cs-attrs-lists.toml").into());
    }
    if args.default_keys {
        attrs_files.push(concat!(env!("CARGO_MANIFEST_DIR"), "/r2cs-attrs-keys.toml").into());
    }
    let manifest_dir = if manifest_path.is_dir() { manifest_path.as_path() } else { manifest_path.parent().unwrap() };
    let local = manifest_dir.join("r2cs-attrs.toml");
    let canonical = |p: &str| std::path::Path::new(p).canonicalize().ok();
    if local.exists() && !attrs_files.iter().any(|path| canonical(path) == canonical(&local.to_string_lossy())) {
        attrs_files.push(local.to_string_lossy().into_owned());
    }
    let attrs_files = (attrs_files.into_iter())
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            (path, text)
        })
        .collect::<Vec<_>>();
    if let Err(errors) = hir::attach_db(db, || codegen::injected_attrs::load(db, &attrs_files, &args.crate_name)) {
        for error in errors {
            eprintln!("error: {error}");
        }
        std::process::exit(2);
    }

    if let Some(path) = &args.dump_impls {
        hir::attach_db(db, || dump_impls(db, &vfs, path));
        return;
    }

    let mut code = code_header("VrcGetVpm");

    hir::attach_db(db, || {
        for &krate in &crates {
            let name = krate.display_name(db);
            //println!("crate map: {name:?}: {krate:?}");
            if name
                .as_ref()
                .map(|x| x.crate_name().as_str())
                .is_none_or(|x| x != args.crate_name.as_str())
            {
                continue;
            }
            eprintln!("Transpiling crate: {}", name.unwrap());

            let mut generator = codegen::CodeGenerator::new(db, &vfs, krate);
            generator.cs_lists = args.cs_lists;
            generator.int_sizes = args.int_sizes;
            generator.default_keys = args.default_keys;
            generator.emit_crate(krate, &mut code);
        }
    });
    println!("{}", code.finish());

    let errors = codegen::diagnostics::error_count();
    if errors != 0 {
        eprintln!("error: {errors} unsupported construct(s); the C# output does not build");
        std::io::Write::flush(&mut std::io::stdout()).unwrap();
        std::process::exit(1);
    }
}

/// Prints the impls of the trait at `path` (`crate::module::Trait`): the module of each impl, its
/// self type and where it is.
fn dump_impls(db: &dyn HirDatabase, vfs: &Vfs, path: &str) {
    use ra_internal::DebugDisplay;
    let mut segments = path.split("::");
    let crate_name = segments.next().unwrap();
    let krate = (hir::Crate::all(db).into_iter())
        .find(|k| k.display_name(db).is_some_and(|n| n.crate_name().as_str() == crate_name))
        .unwrap_or_else(|| panic!("no crate {crate_name}"));
    let segments = segments.collect::<Vec<_>>();
    let (trait_name, module_path) = segments.split_last().expect("no trait name");
    let mut module = krate.root_module(db);
    for name in module_path {
        module = (module.children(db))
            .find(|m| m.name(db).is_some_and(|n| n.as_str() == *name))
            .unwrap_or_else(|| panic!("no module {name}"));
    }
    let trait_ = (module.declarations(db).into_iter())
        .find_map(|d| match d {
            hir::ModuleDef::Trait(t) if t.name(db).as_str() == *trait_name => Some(t),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no trait {trait_name}"));
    let mut lines = vec![];
    for impl_ in hir::Impl::all_for_trait(db, trait_) {
        let module = impl_.module(db);
        let module_path = (module.path_to_root(db).into_iter().rev())
            .map(|m| match m.name(db) {
                Some(n) => n.as_str().to_owned(),
                None => (m.krate(db).display_name(db))
                    .map_or("?".to_owned(), |n| n.crate_name().as_str().to_owned()),
            })
            .collect::<Vec<_>>()
            .join("::");
        // the file of the impl, or of the macro call that expands to it
        let source = hir::HasSource::source(impl_, db)
            .map(|src| vfs.file_path(src.file_id.original_file(db).file_id(db)).to_string());
        lines.push(format!(
            "{module_path}\t{}\t{}",
            impl_.self_ty(db).debug_display(db),
            source.unwrap_or_default(),
        ));
    }
    lines.sort();
    for line in lines {
        println!("{line}");
    }
}

fn code_header(root_namespace: &str) -> Code {
    let mut out = Code::new();

    out.wln("// Auto-generated by rust-to-cs-compiler");
    out.wln("// Do not edit manually.");
    out.wln("#nullable enable");
    out.wln("#pragma warning disable CS0659 // Type overrides Object.Equals(object o) but does not override Object.GetHashCode()");
    out.wln("#pragma warning disable CS0661 // Type defines operator == or operator != but does not override Object.GetHashCode()");
    out.wln("#pragma warning disable CS0660 // Type defines operator == or operator != but does not override Object.Equals(object o)");
    out.wln("#pragma warning disable CS0164 // This label has not been referenced");
    out.wln("using System;");
    out.wln("using System.Collections.Generic;");
    out.wln("using r2CsRuntime;");
    out.wln("using static r2CsRuntime.Helpers;");
    out.blank_line();

    out.wln(format!("namespace {};", root_namespace));
    out.blank_line();

    out
}
