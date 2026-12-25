//! The macro calls of macro files.

use hir::db::HirDatabase;

/// A name for the macro call that the file is expanded from, unique among its siblings: the index
/// of its node, and of the derive macro for a derive (`#[derive(Serialize, Deserialize)]` expands
/// two files from the same item). `None` for a file that is not a macro file.
pub fn macro_call_discriminator(db: &dyn HirDatabase, file: hir::HirFileId) -> Option<String> {
    let call = file.macro_file()?;
    let loc = call.loc(db);
    // the index of the call's node (the item of a derive), which `ancestors_with_macros` skips
    let index = syntax::AstNode::syntax(&loc.to_node_item(db).value).index();
    let kind = match &loc.kind {
        hir_expand::MacroCallKind::Derive { derive_attr_index, derive_index, .. } => {
            format!("d{}_{derive_index}", derive_attr_index.item_tree_index())
        }
        hir_expand::MacroCallKind::Attr { .. } => "a".into(),
        hir_expand::MacroCallKind::FnLike { .. } => "m".into(),
    };
    Some(format!("{kind}_{index}"))
}

/// Whether the file is the expansion of a derive macro.
pub fn is_derive_macro_file(db: &dyn HirDatabase, file: hir::HirFileId) -> bool {
    file.macro_file().is_some_and(|call| matches!(call.loc(db).kind, hir_expand::MacroCallKind::Derive { .. }))
}

/// The display name of the crate of the derive macro that the file is expanded from
/// (`serde_derive` for `#[derive(Deserialize)]` of serde).
pub fn derive_macro_crate_name(db: &dyn HirDatabase, file: hir::HirFileId) -> Option<String> {
    let call = file.macro_file()?;
    let loc = call.loc(db);
    if !matches!(loc.kind, hir_expand::MacroCallKind::Derive { .. }) {
        return None;
    }
    let krate = hir::Crate::from(loc.def.krate);
    Some(krate.display_name(db)?.to_string())
}
