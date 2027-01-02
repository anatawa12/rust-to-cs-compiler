use super::{CodeGenerator, generic_args, names, output::Code};
use crate::codegen::body::EirEmitter;
use crate::codegen::body::ItemInBody;
use crate::codegen::item_exclusion::{is_r2cs_native, should_emit};
use crate::codegen::simple_extensions::*;
use crate::codegen::ty::generic_types;
use hir::{AssocItem, GenericDef, HasContainer, Impl, ItemContainer, Trait, Type};
use itertools::Itertools;
use ra_internal::*;
use std::collections::HashMap;

/// Generates C# type declarations from Rust HIR types.
impl<'db> CodeGenerator<'db> {
    /// Emit a trait → C# interface (non-dyn form, with Self F-bound).
    #[tracing::instrument(skip(self, out), fields(trait = %t.debug_display(self.db)))]
    pub fn emit_trait(&self, out: &mut Code, t: Trait) {
        // the items in the default methods go to the module (see `hoist_locals`)
        self.hoist_locals(out, t.module(self.db), |out| self.emit_trait_inner(out, t))
    }

    fn emit_trait_inner(&self, out: &mut Code, t: Trait) {
        // its impls are extension methods (see `is_inherent_trait`)
        if self.is_inherent_trait(t) || super::item_exclusion::has_attr(t, "r2cs_skip", self.db) {
            return;
        }
        if self.is_witness_trait(t) {
            return self.emit_witness_trait(out, t);
        }
        let db = self.db;

        let name = t.name(db);
        let cs_iface = names::trait_name(name.as_str());

        let (all_params, constraints) = self.generic_def_params_cs(t.into());

        if !t.dyn_compatibility_violations(db).is_empty() {
            out.wln("// dyn incompatible");
        } else {
            out.wln("// dyn compatible");
        }

        let self_ty_param = generic_types(&hir::GenericDef::from(t).params0(db))
            .next()
            .unwrap();
        let super_traits = (self_ty_param.trait_bounds_with_args(db).into_iter())
            .filter(|&(super_trait, _)| super_trait != t);

        let generics = if all_params.is_empty() {
            String::new()
        } else {
            format!("<{}>", all_params.join(", "))
        };
        write!(out, "public interface {cs_iface}{generics}");
        {
            // super traits
            let mut bases = (super_traits.clone())
                .map(|(super_trait, args)| self.cs_path_with_args(super_trait, args))
                .collect::<Vec<_>>();
            // values of the trait are released by `Dispose` (see `needs_dispose`)
            if self.disposable_traits.contains(&t) {
                bases.push("System.IDisposable".into());
            }
            if !bases.is_empty() {
                out.w(" : ").w(bases.join(", "));
            }
        }
        writeln!(out);
        out.indent();
        for constraint in constraints {
            out.w("where ").wln(constraint);
        }
        out.dedent();
        out.open_brace();

        for item in t.items(db) {
            match item {
                AssocItem::Function(f) if !should_emit(f, db) || self.is_dropped_default(f) => {}
                AssocItem::Function(f) => {
                    if f.has_self_param(db) {
                        self.emit_function_signature(out, f, "", CsFunctionType::Normal, None);
                        out.wln(";");
                    }
                }
                AssocItem::Const(c) => {
                    if let Some(cn) = c.name(db) {
                        let c_name = names::const_name(cn.as_str());
                        let c_ty = self.rust_type_to_cs(&c.ty(db));
                        out.wln(format!("{} {}(); // const", c_ty, c_name));
                    }
                }
                AssocItem::TypeAlias(a) => {
                    let a_name = names::assoc_type_param(a.name(db).as_str());
                    out.wln(format!("// type {};", a_name));
                }
            }
        }

        // a function without `self` is called on a witness, which a trait whose values implement
        // its interface does not have
        if t.has_static_methods(db) {
            let id = "r2cs_unsupported_static_method_of_interface_trait";
            super::diagnostics::error(
                id,
                format!("`{}`: a function without `self` of a trait that is not a witness trait", t.name(db).as_str()),
                "<unknown>",
            );
            out.wln(format!("{id} m_StaticMethods();"));
        }

        out.wln("public static class Defaults");
        out.open_brace();

        for item in t.items(db) {
            let AssocItem::Function(f) = item else {
                continue;
            };
            if !f.has_body(db) {
                continue;
            }
            self.emit_function_inner(out, f, None, CsFunctionType::TraitDefaultImpl);
        }
        out.close_brace();

        out.close_brace();
        out.blank_line();
    }

    /// Emits a witness trait (see `witness`): an interface whose functions take `self` as their
    /// first parameter, with the default methods in `Defaults<W..>`, which takes the witnesses of
    /// `Self` and of the parameters of the trait.
    fn emit_witness_trait(&self, out: &mut Code, t: Trait) {
        let db = self.db;
        // and the traits with such a supertrait (`DeserializeOwned`), which is all they are
        if self.is_delegate_trait(t) || self.trait_env_goals(t).iter().any(|g| self.is_delegate_trait(g.trait_)) {
            return;
        }

        let cs_iface = names::trait_name(t.name(db).as_str());
        let (all_params, constraints) = self.generic_def_params_cs(t.into());

        // partial: an r2cs_native default method is hand-written in `Defaults`
        write!(out, "public partial interface {cs_iface}{}", self.format_generics(&all_params));
        if self.disposable_traits.contains(&t) {
            out.w(" : System.IDisposable");
        }
        writeln!(out);
        out.indent();
        for constraint in &constraints {
            out.w("where ").wln(constraint);
        }
        out.dedent();
        out.open_brace();

        for item in t.items(db) {
            match item {
                AssocItem::Function(f) if !should_emit(f, db) || self.is_dropped_default(f) => {}
                AssocItem::Function(f) => {
                    let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
                    self.emit_function_signature(out, f, "", CsFunctionType::Witness, None);
                    out.wln(";");
                }
                AssocItem::Const(c) => {
                    if let Some(cn) = c.name(db) {
                        let c_name = names::const_name(cn.as_str());
                        let c_ty = self.rust_type_to_cs(&c.ty(db));
                        out.wln(format!("{} {}(); // const", c_ty, c_name));
                    }
                }
                AssocItem::TypeAlias(a) => {
                    let a_name = names::assoc_type_param(a.name(db).as_str());
                    out.wln(format!("// type {};", a_name));
                }
            }
        }

        let env = self.trait_env_goals(t);
        let witness_params = self.witness_param_names(&env);
        out.w("public static partial class Defaults").wln(self.format_generics(&witness_params));
        out.indent();
        for (name, goal) in witness_params.iter().zip(&env) {
            out.w("where ").wln(self.witness_constraint_cs(name, goal));
        }
        out.dedent();
        out.open_brace();
        {
            let _env = self.witness_env_scope(&env);
            for item in t.items(db) {
                let AssocItem::Function(f) = item else {
                    continue;
                };
                if !f.has_body(db) || self.is_dropped_default(f) {
                    continue;
                }
                self.emit_function_inner(out, f, None, CsFunctionType::TraitDefaultImpl);
            }
        }
        out.close_brace();

        self.emit_witness_via(out, t, &cs_iface, &all_params);

        let split = self.is_split_defaults_trait(t);
        if split {
            self.emit_split_default_ifaces(out, t, &cs_iface, &all_params, &env);
        }

        out.close_brace();
        out.blank_line();

        if split {
            self.emit_split_bundle(out, t, &cs_iface, &all_params, &constraints, None);
            // the small bundles of the impls with one default method (see `split_bundle_methods`)
            for f in self.split_bundle_methods(t) {
                self.emit_split_bundle(out, t, &cs_iface, &all_params, &constraints, Some(f));
            }
        } else {
            self.emit_witness_bundle(out, t, &all_params, &constraints);
        }

        if self.dyn_witness_unsupported(t).is_none() {
            self.emit_dyn_witness_trait(out, t);
        }
    }

    /// Emits `Via<W>` in the interface of a witness trait: its methods with `W` of only this
    /// interface, for a call on a witness type parameter whose constraints have more than one method
    /// of the name (`fmt` of `Debug` and `Display` for `T: Error`, see `witness_receiver_cs`).
    fn emit_witness_via(&self, out: &mut Code, t: Trait, cs_iface: &str, all_params: &[String]) {
        let db = self.db;
        out.wln("public static class Via<W_Via>");
        out.indent();
        out.wln(format!("where W_Via : struct, {cs_iface}{}", self.format_generics(all_params)));
        out.dedent();
        out.open_brace();
        for f in (t.items(db).into_iter()).filter_map(|item| item.as_function()) {
            if !should_emit(f, db) || self.is_dropped_default(f) {
                continue;
            }
            let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
            self.emit_function_signature(out, f, "", CsFunctionType::TraitDefaultImpl, None);
            let (tp_names, _) = self.generic_def_params_cs(f.into());
            let args = (f.has_self_param(db).then(|| "self".to_string()))
                .into_iter()
                .chain(self.param_names_cs(f))
                .join(", ");
            out.wln("");
            out.indent();
            out.wln(format!(
                "=> default(W_Via).{}{}({args});",
                self.function_name(f),
                self.format_generics(&tp_names)
            ));
            out.dedent();
        }
        out.close_brace();
    }

    /// Emits the nested interfaces `Required` and `Method_F`, and `DefaultMethods`, of a trait with
    /// `r2cs_split_defaults` (see `is_split_defaults_trait`).
    fn emit_split_default_ifaces(
        &self,
        out: &mut Code,
        t: Trait,
        cs_iface: &str,
        all_params: &[String],
        env: &[crate::codegen::witness::WitnessGoal<'db>],
    ) {
        let db = self.db;
        let w_self = format!("W_Self : struct, {cs_iface}{}", self.format_generics(all_params));
        // `Defaults` takes the witness of `Self: Trait` only
        if env.len() != 1 {
            let id = "r2cs_unsupported_split_defaults";
            super::diagnostics::error(
                id,
                format!("`{}`: r2cs_split_defaults of a trait with bounds", t.name(db).as_str()),
                "<unknown>",
            );
            out.wln(format!("{id} m_SplitDefaults();"));
            return;
        }
        let functions = (t.items(db).into_iter()).filter_map(|item| item.as_function()).collect::<Vec<_>>();
        out.wln("public interface Required");
        out.open_brace();
        for &f in functions.iter().filter(|&&f| should_emit(f, db) && !f.has_body(db)) {
            let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
            self.emit_function_signature(out, f, "", CsFunctionType::Witness, None);
            out.wln(";");
        }
        out.close_brace();
        let defaults = self.split_default_methods(t);
        for &f in &defaults {
            out.wln(format!("public interface {}", self.split_method_iface_name(f)));
            out.open_brace();
            let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
            *self.next_signature_generic.borrow_mut() = Some(("W_Self".into(), w_self.clone()));
            self.emit_function_signature(out, f, "", CsFunctionType::Witness, None);
            out.wln(";");
            out.close_brace();
        }
        let ifaces = defaults.iter().map(|&f| self.split_method_iface_name(f)).collect::<Vec<_>>();
        out.w("public struct DefaultMethods");
        if !ifaces.is_empty() {
            out.w(" : ").w(ifaces.join(", "));
        }
        out.wln("");
        out.open_brace();
        for &f in &defaults {
            let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
            *self.next_signature_generic.borrow_mut() = Some(("W_Self".into(), w_self.clone()));
            self.emit_function_signature(out, f, "", CsFunctionType::Witness, None);
            let (tp_names, _) = self.generic_def_params_cs(f.into());
            let args = std::iter::once("self".to_string()).chain(self.param_names_cs(f)).join(", ");
            out.wln("");
            out.indent();
            out.wln(format!(
                "=> Defaults<W_Self>.{}{}({args});",
                self.function_name(f),
                self.format_generics(&tp_names)
            ));
            out.dedent();
        }
        out.close_brace();
    }

    /// Emits `w_Trait<.., W_Required, W_F..>` of a trait with `r2cs_split_defaults` (see
    /// `is_split_defaults_trait`): the witness of an impl, which implements the interface of the
    /// trait with `W_Required` and the `W_F` of each default method. With `only`, emits the small
    /// bundle of an impl with that default method only (`split_bundle_methods`), which calls
    /// `DefaultMethods` for the other default methods.
    fn emit_split_bundle(
        &self,
        out: &mut Code,
        t: Trait,
        cs_iface: &str,
        all_params: &[String],
        constraints: &[String],
        only: Option<hir::Function>,
    ) {
        let db = self.db;
        let iface = format!("{cs_iface}{}", self.format_generics(all_params));
        let defaults = (self.split_default_methods(t).into_iter())
            .filter(|&f| only.is_none_or(|only| only == f))
            .collect::<Vec<_>>();
        let slot_of = |f: hir::Function| format!("W_{}", &self.split_method_iface_name(f)["Method_".len()..]);
        let slots = std::iter::once("W_Required".to_string()).chain(defaults.iter().map(|&f| slot_of(f))).collect::<Vec<_>>();
        let type_params = all_params.iter().cloned().chain(slots.iter().cloned()).collect::<Vec<_>>();
        let bundle = format!("{}{}", self.split_bundle_name(t, only), self.format_generics(&type_params));
        out.wln(format!("public struct {bundle} : {iface}"));
        out.indent();
        for constraint in constraints {
            out.w("where ").wln(constraint);
        }
        out.wln(format!("where W_Required : struct, {iface}.Required"));
        for &f in &defaults {
            out.wln(format!("where {} : struct, {iface}.{}", slot_of(f), self.split_method_iface_name(f)));
        }
        out.dedent();
        out.open_brace();
        for f in (t.items(db).into_iter()).filter_map(|item| item.as_function()) {
            if !should_emit(f, db) {
                continue;
            }
            let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
            self.emit_function_signature(out, f, "", CsFunctionType::Witness, None);
            let (tp_names, _) = self.generic_def_params_cs(f.into());
            let args = (f.has_self_param(db).then(|| "self".to_string()))
                .into_iter()
                .chain(self.param_names_cs(f))
                .join(", ");
            let (slot, generics) = if f.has_body(db) {
                let slot = if defaults.contains(&f) { slot_of(f) } else { format!("{iface}.DefaultMethods") };
                (slot, std::iter::once(bundle.clone()).chain(tp_names).collect::<Vec<_>>())
            } else {
                ("W_Required".to_string(), tp_names)
            };
            out.wln("");
            out.indent();
            out.wln(format!("=> default({slot}).{}{}({args});", self.function_name(f), self.format_generics(&generics)));
            out.dedent();
        }
        out.close_brace();
        out.blank_line();
    }

    /// Emits `w_Trait`, the bundle of a witness trait with supertraits: the witness of a concrete
    /// type for a witness type parameter of the trait, which proves the supertraits too (see
    /// `witness_cs`). It takes the witnesses of the trait and of its supertraits, and implements the
    /// methods of all of them explicitly by calling those.
    fn emit_witness_bundle(&self, out: &mut Code, t: Trait, all_params: &[String], constraints: &[String]) {
        let db = self.db;
        let params = hir::GenericDef::from(t).params0(db);
        let identity = crate::codegen::witness::WitnessGoal::new(t, generic_types(&params).map(|x| x.ty(db)).collect());
        let closure = self.witness_closure(&identity);
        if closure.is_empty() {
            return;
        }
        let goals = std::iter::once(identity).chain(closure).collect::<Vec<_>>();
        let witness_names = self.witness_param_names(&goals);
        let ifaces = goals.iter().map(|goal| self.witness_interface_cs(goal)).collect::<Vec<_>>();
        let type_params = all_params.iter().cloned().chain(witness_names.iter().cloned()).collect::<Vec<_>>();
        out.wln(format!(
            "public struct {}{} : {}",
            Self::bundle_name(t, db),
            self.format_generics(&type_params),
            ifaces.join(", ")
        ));
        out.indent();
        for constraint in constraints {
            out.w("where ").wln(constraint);
        }
        for (name, iface) in witness_names.iter().zip(&ifaces) {
            out.wln(format!("where {name} : struct, {iface}"));
        }
        out.dedent();
        out.open_brace();
        for ((goal, name), iface) in goals.iter().zip(&witness_names).zip(&ifaces) {
            for f in (goal.trait_.items(db).into_iter()).filter_map(|item| item.as_function()) {
                // the unstable methods of a trait of another crate are not in its ex crate (as in
                // the impls)
                if !should_emit(f, db)
                    || self.is_dropped_default(f)
                    || hir::HasCrate::krate(&goal.trait_, db) != hir::HasCrate::krate(&t, db) && f.is_unstable(db)
                {
                    continue;
                }
                let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));
                let self_def = hir::GenericDef::from(f);
                let type_args = (goal.args.iter())
                    .map(|ty| ty.with_owner(self_def))
                    .chain(generic_types(&self_def.params0(db)).map(|param| param.ty(db)))
                    .collect::<Vec<_>>();
                let instantiate = Some((type_args.as_slice(), hir::GenericDef::from(t)));
                let ret_ty = self.emitted_ret_ty(f);
                let ret_ty = ret_ty.normalize_in_own_env(db).try_instantiate(db, instantiate.map(|x| x.0)).try_with_owner(instantiate.map(|x| x.1));
                let cs_ret = self.cs_ret_type(f, &ret_ty);
                let params = self.build_param_list(f, CsFunctionType::Witness, instantiate);
                let (tp_names, _) = self.generic_def_params_cs(f.into());
                let generics = self.format_generics(&tp_names);
                let fn_name = self.function_name(f);
                let args = (f.has_self_param(db).then(|| "self".to_string()))
                    .into_iter()
                    .chain(self.param_names_cs(f))
                    .join(", ");
                out.wln(format!("{cs_ret} {iface}.{fn_name}{generics}({params})"));
                out.indent();
                out.wln(format!("=> default({name}).{fn_name}{generics}({args});"));
                out.dedent();
            }
        }
        out.close_brace();
        out.blank_line();
    }

    /// Emits `d_Trait`, the C# type of `dyn Trait` of a witness trait, with `d_Trait.Of`, which
    /// wraps a value and its witnesses, and `Impl_Trait_for_Dyn_Trait`, the witness of
    /// `dyn Trait` (see `witness`).
    ///
    /// `d_Trait` extends the `d_Super` of the supertraits, so that `dyn Trait` upcasts to
    /// `dyn Super` by a C# conversion. `Of` takes the witnesses of the supertraits too, and
    /// implements their methods explicitly, as methods of the same name may be in more than one
    /// of the traits (`fmt` of `Display` and `Debug`). `Impl_Super_for_Dyn_Trait` is the witness
    /// of `dyn Trait: Super`.
    fn emit_dyn_witness_trait(&self, out: &mut Code, t: Trait) {
        let db = self.db;
        let (all_params, constraints) = self.generic_def_params_cs(t.into());
        // the parameters of the trait without `Self`
        let trait_params = all_params[1..].to_vec();
        let dyn_iface = generic_args(names::dyn_trait_name(t.name(db).as_str()), &trait_params);
        let methods_of = |t: Trait| {
            (t.items(db).into_iter())
                .filter_map(|item| item.as_function())
                .filter(|&f| should_emit(f, db))
                .collect::<Vec<_>>()
        };
        let methods = methods_of(t);
        // the supertraits do not have parameters but `Self` (see `dyn_witness_unsupported`)
        let super_goals = self.dyn_supertrait_goals(t);
        let supers = (super_goals.iter())
            .map(|goal| (goal.trait_, self.dyn_witness_iface_cs(goal.trait_, vec![])))
            .collect::<Vec<_>>();
        let env = self.trait_env_goals(t);
        let witness_params = self.witness_param_names(&env);
        // the witness of `Self: Trait` proves the supertraits too (see `elaborate_witness_goals`)
        let _env = self.witness_env_scope(&env);
        let goal_of = |trait_: Trait| {
            (env.iter().chain(&super_goals)).find(|goal| goal.trait_ == trait_).unwrap().clone()
        };
        let witness_of = |trait_: Trait| self.witness_cs(&goal_of(trait_));
        let receiver_of = |trait_: Trait, method: &str| self.witness_receiver_cs(&goal_of(trait_), method);

        let bases = supers.iter().map(|(_, iface)| iface.as_str()).join(", ");
        out.w(format!("public interface {dyn_iface}"));
        if !bases.is_empty() {
            out.w(" : ").w(&bases);
        }
        out.wln("");
        out.indent();
        for constraint in &constraints {
            out.w("where ").wln(constraint);
        }
        out.dedent();
        out.open_brace();
        for &f in &methods {
            self.emit_function_signature(out, f, "", CsFunctionType::Normal, None);
            out.wln(";");
        }

        out.wln(format!(
            "public sealed class Of{}(P_Self value) : {dyn_iface}",
            self.format_generics(&std::iter::once("P_Self".to_string()).chain(witness_params.iter().cloned()).collect::<Vec<_>>())
        ));
        out.indent();
        for (name, goal) in witness_params.iter().zip(&env) {
            out.w("where ").wln(self.witness_constraint_cs(name, goal));
        }
        out.dedent();
        out.open_brace();
        for &f in &methods {
            self.emit_function_signature(out, f, "", CsFunctionType::Normal, None);
            let (tp_names, _) = self.generic_def_params_cs(f.into());
            let args = std::iter::once("value".to_string()).chain(self.param_names_cs(f)).join(", ");
            out.wln("");
            out.indent();
            out.wln(format!(
                "=> {}.{}{}({args});",
                receiver_of(t, &self.function_name(f)),
                self.function_name(f),
                self.format_generics(&tp_names)
            ));
            out.dedent();
        }
        // `Display` as the C# string, for the hand-written C#
        if let Some(display) = std::iter::once(t)
            .chain(supers.iter().map(|&(trait_, _)| trait_))
            .find(|&trait_| self.is_core_display_trait(trait_))
        {
            out.wln(format!(
                "public override string ToString() => r2CsRuntime.FmtHelper.Display<P_Self, {}>(value);",
                witness_of(display)
            ));
        }
        for (super_trait, super_iface) in &supers {
            for f in methods_of(*super_trait) {
                // a dyn compatible trait has no generic methods
                let ret_ty = self.emitted_ret_ty(f);
                let cs_ret = self.cs_ret_type(f, &ret_ty);
                let params = self.build_param_list(f, CsFunctionType::Normal, None);
                let name = self.function_name(f);
                let args = std::iter::once("value".to_string()).chain(self.param_names_cs(f)).join(", ");
                out.wln(format!("{cs_ret} {super_iface}.{name}({params})"));
                out.indent();
                out.wln(format!("=> {}.{name}({args});", receiver_of(*super_trait, &name)));
                out.dedent();
            }
        }
        out.close_brace();
        out.close_brace();
        out.blank_line();

        // the witnesses of `dyn Trait`: `dyn Trait: Trait` and `dyn Trait: Super`
        for (implemented, iface) in std::iter::once((t, dyn_iface.clone())).chain(supers.iter().cloned()) {
            let implemented_params = if implemented == t { trait_params.clone() } else { vec![] };
            let self_iface = generic_args(
                self.trait_itf_cs(implemented),
                std::iter::once(dyn_iface.clone()).chain(implemented_params),
            );
            out.wln(format!(
                "public partial struct {}{} : {self_iface}",
                self.dyn_witness_impl_name(t, implemented),
                self.format_generics(&trait_params)
            ));
            out.indent();
            for constraint in &constraints {
                out.w("where ").wln(constraint);
            }
            out.dedent();
            out.open_brace();
            for f in methods_of(implemented) {
                let (tp_names, _) = self.generic_def_params_cs(f.into());
                let ret_ty = self.emitted_ret_ty(f);
                let cs_ret = self.cs_ret_type(f, &ret_ty);
                let params = std::iter::once(format!("{dyn_iface} self"))
                    .chain(Some(self.build_param_list(f, CsFunctionType::Normal, None)).filter(|x| !x.is_empty()))
                    .join(", ");
                let name = self.function_name(f);
                let generics = self.format_generics(&tp_names);
                let args = self.param_names_cs(f).join(", ");
                // the methods of a supertrait are implemented explicitly by `Of`
                let receiver = if implemented == t { "self".to_string() } else { format!("(({iface})self)") };
                out.wln(format!("public {cs_ret} {name}{generics}({params})"));
                out.indent();
                out.wln(format!("=> {receiver}.{name}{generics}({args});"));
                out.dedent();
            }
            out.close_brace();
            out.blank_line();
        }
    }

    /// The C# names of the parameters of the function without `self`, as `build_param_list` names
    /// them.
    pub fn param_names_cs(&self, f: hir::Function) -> Vec<String> {
        let db = self.db;
        (f.params_without_self(db).iter().enumerate())
            .map(|(i, param)| {
                (param.name(db))
                    .map(|n| names::local_name(n.as_str(), 0))
                    .unwrap_or_else(|| format!("p_{i}"))
            })
            .chain(self.delegate_param_names(&self.witness_goals(f.into(), &[], &[])))
            .collect()
    }

    pub fn emit_function(&self, out: &mut Code, f: hir::Function, impl_ctx: Option<Impl>) {
        self.emit_function_inner(out, f, impl_ctx, CsFunctionType::Normal);
    }

    #[tracing::instrument(skip(self, out), fields(function = %f.debug_display(self.db)))]
    pub fn emit_function_inner(
        &self,
        out: &mut Code,
        f: hir::Function,
        impl_ctx: Option<Impl>,
        cs_type: CsFunctionType,
    ) {
        let db = self.db;
        let _scope = tracing::info_span!(
            "emit_function",
            f = %f.debug_display(db),
        )
        .entered();

        if !should_emit(f, db) {
            return;
        }

        if let Some(impl_) = impl_ctx {
            self.register_inherent_impl_param_names(impl_);
        }
        let _env = self.witness_env_scope(&self.witness_goals(f.into(), &[], &[]));

        // Determine the class this method belongs to
        let cs_self = impl_ctx
            .map(|i| self.rust_type_to_cs(&i.self_ty(db)))
            .unwrap_or_else(|| "/* top-level */".to_string());

        if is_r2cs_native(f, db) {
            writeln!(out, "// [r2cs_native] - add implementation in r2CsNative/",);
            self.emit_function_signature(out, f, "partial ", cs_type, None);
            out.wln(";");
            return;
        }

        // (a derived function: below, with the signature of the method of the trait)
        if let Some(body) = self.cs_body(f, impl_ctx)
            && !f.is_builtin_derive(db)
        {
            // the block of an async function is the body of an `async` method: what it throws is the
            // error of the task
            let is_async_block = f.is_async(db) && body.starts_with("{{");
            self.emit_function_signature(out, f, if is_async_block { "async " } else { "" }, cs_type, None);
            self.emit_cs_body(out, f, &body, cs_type);
            return;
        }

        // `deserialize` of `#[derive(Deserialize)]`, with the deserializer fixed
        if let Some(impl_) = impl_ctx
            && self.try_emit_derived_deserialize(out, f, impl_, cs_type)
        {
            return;
        }

        // `deserialize` of an identifier of serde_derive (see `serde_identifier`)
        if let Some(impl_) = impl_ctx
            && f.name(db).as_str() == "deserialize"
            && impl_.trait_(db).is_some_and(|t| t.name(db).as_str() == "Deserialize")
            && let Some(adt) = impl_.self_ty(db).as_adt()
            && let Some(identifier) = super::serde_identifier::serde_identifier_of_adt(adt, db)
        {
            let flat = match adt {
                hir::Adt::Enum(e) if identifier.flat => super::serde_identifier::flat_other_type(e, db),
                _ => None,
            };
            self.emit_identifier_deserialize(out, f, cs_type, &identifier, flat);
            return;
        }

        let is_async = f.is_async(db);

        writeln!(out, "// method on {}", cs_self);
        if f.is_builtin_derive(db) {
            let ItemContainer::Impl(impl_) = f.container(db) else {
                panic!("expected impl container for builtin derive");
            };
            let trait_ref = impl_.trait_ref(db).unwrap();
            let base_method = *(trait_ref.trait_().items(db))
                .iter()
                .filter_map(|x| variant_or_none!(x, hir::AssocItem::Function))
                .find(|x| x.name(db) == f.name(db))
                .unwrap();

            let generics = (trait_ref.generic_types(db).flatten())
                .chain(
                    generic_types(&GenericDef::from(base_method).params0(db))
                        .map(|x| x.ty(db).with_owner(impl_)),
                )
                .collect::<Vec<_>>();
            self.emit_function_signature(
                out,
                base_method,
                "",
                cs_type,
                Some((&generics, impl_.into())),
            );
            // the derived functions have no parameters of their own: the names are those of the
            // method of the trait
            let body = crate::codegen::item_exclusion::r2cs_cs(f, db)
                .or_else(|| self.exception_fmt_body(base_method, Some(impl_)));
            if let Some(body) = body {
                self.emit_cs_body(out, base_method, &body, cs_type);
                return;
            }

            out.wln("");
            out.open_brace();
            let mut emitter = EirEmitter::new(self, is_async, cs_type);
            if !emitter.emit_builtin_derive_body(
                impl_,
                trait_ref.trait_(),
                base_method,
                &generics,
                out,
            ) {
                let eir_fn = self.eir_sem.eir_node(f).unwrap();
                emitter.emit_function_body(eir_fn, out);
            }
            out.close_brace();

            self.deferred_of_function(out, emitter.deferred(), f.module(self.db));
        } else {
            let try_pattern = crate::codegen::item_exclusion::is_try_pattern(f, db)
                && self.emit_try_pattern_overload(out, f, cs_type);
            self.next_signature_try_pattern.set(try_pattern);
            self.emit_function_signature(
                out,
                f,
                if is_async { "async " } else { "" },
                cs_type,
                None,
            );

            out.wln("");
            out.open_brace();
            // Try to generate a real body using BodyGen
            let eir_fn = self.eir_sem.eir_node(f).unwrap();
            let mut emitter = EirEmitter::new(self, is_async, cs_type);
            emitter.try_pattern = try_pattern;
            emitter.emit_function_body(eir_fn, out);
            out.close_brace();

            if crate::codegen::item_exclusion::is_ok_variant(f, db) {
                self.emit_ok_variant(out, f, cs_type);
            }

            self.deferred_of_function(out, emitter.deferred(), f.module(self.db));
        }
        out.blank_line();
    }

    fn option_cs(&self, value: &hir::Type<'db>) -> String {
        format!("crt_Core.mod_Option.s_Option<{}>", self.rust_type_to_cs(value))
    }

    fn is_match_of_results(&self, f: hir::Function) -> bool {
        use syntax::ast::{self, HasArgList, HasName};
        let db = self.db;
        let Some(source) = self.eir_sem.source(f) else { return false };
        let Some(ast::Expr::MatchExpr(tail)) = source.value.body().and_then(|b| b.tail_expr()) else {
            return false;
        };
        tail.match_arm_list().into_iter().flat_map(|l| l.arms()).all(|arm| {
            matches!(arm.expr(), Some(ast::Expr::CallExpr(call))
                if call.expr().is_some_and(|c| matches!(c.to_string().as_str(), "Ok" | "Err")))
        })
    }

    /// `m_OkF` of a function of `r2cs_ok_variant`: its body with `Some` for `return` and `None`
    /// for the errors.
    fn emit_ok_variant(&self, out: &mut Code, f: hir::Function, cs_type: CsFunctionType) {
        let db = self.db;
        let eir_fn = self.eir_sem.eir_node(f).unwrap();
        // each arm of the tail `match` is `Ok(..)` or `Err(..)`: an error of a call in the body
        // (`?`) would be thrown instead of being `None`
        if f.is_async(db) || !self.is_match_of_results(f) {
            crate::codegen::diagnostics::error(
                "r2cs_unsupported_ok_variant",
                "`r2cs_ok_variant` is for a function whose body is a `match` with `Ok(..)` and `Err(..)` arms",
                f.name(db).as_str(),
            );
            return;
        }
        let option = self.option_cs(&self.emitted_ret_ty(f));
        out.blank_line();
        self.next_signature_ok_variant.set(true);
        self.emit_function_signature(out, f, "", cs_type, None);
        out.wln("");
        out.open_brace();
        let mut emitter = EirEmitter::new(self, false, cs_type);
        emitter.ok_variant_option = Some(option);
        emitter.emit_function_body(eir_fn, out);
        out.close_brace();
    }

    /// The overload returning the `Option` of a function of `r2cs_try_pattern`. False if the
    /// function cannot be one.
    fn emit_try_pattern_overload(&self, out: &mut Code, f: hir::Function, cs_type: CsFunctionType) -> bool {
        let db = self.db;
        let ret_ty = f.ret_ty(db);
        let option = (ret_ty.as_adt_with_args())
            .filter(|(adt, _)| self.lang_items.Option().map(Into::into) == Some(*adt))
            .is_some();
        if !option || f.has_self_param(db) || f.is_async(db) || !self.generic_def_params_cs(f.into()).0.is_empty() {
            crate::codegen::diagnostics::error(
                "r2cs_unsupported_try_pattern",
                "`r2cs_try_pattern` is for a function without `self` and generics that returns an `Option`",
                f.name(db).as_str(),
            );
            return false;
        }
        self.emit_function_signature(out, f, "", cs_type, None);
        let option_cs = self.rust_type_to_cs(&ret_ty);
        let mut args = self.param_names_cs(f);
        args.push("out var r2cs_value".to_string());
        out.wln("");
        out.indent();
        out.wln(format!(
            "=> {}({}) ? {option_cs}.Some(r2cs_value) : {option_cs}.None;",
            self.function_name(f),
            args.join(", "),
        ));
        out.dedent();
        out.blank_line();
        true
    }

    /// `deserialize` of an identifier enum of serde_derive, which is a `uint`: it calls
    /// `deserialize_identifier` of `r2cs_serde` with the names (see `serde_identifier`).
    fn emit_identifier_deserialize(
        &self,
        out: &mut Code,
        f: hir::Function,
        cs_type: CsFunctionType,
        identifier: &super::serde_identifier::SerdeIdentifier,
        // `Content`, for a flat identifier
        flat: Option<Type<'db>>,
    ) {
        let names = identifier.names.iter().map(|(name, _)| format!("\"{}\"", super::body::escape_cs(name))).join(", ");
        let indexes = identifier.names.iter().map(|(_, index)| format!("{index}u")).join(", ");
        out.wln(format!("private static readonly {} s_identifier_names = new string[] {{ {names} }};", self.slice_type_cs("string")));
        out.wln(format!("private static readonly {} s_identifier_indexes = new uint[] {{ {indexes} }};", self.slice_type_cs("uint")));
        self.emit_function_signature(out, f, "", cs_type, None);
        let (tp_names, _) = self.generic_def_params_cs(f.into());
        let deserializer = self.param_names_cs(f).join(", ");
        out.wln("");
        out.indent();
        if let Some(other) = flat {
            let Some((seed, seed_trait)) = super::serde_identifier::content_visitor(self.db) else {
                out.wln("=> r2cs_unsupported_flat_identifier;");
                out.dedent();
                crate::codegen::diagnostics::error(
                    "r2cs_unsupported_flat_identifier",
                    "serde's `ContentVisitor` to read the other keys of a struct with flattened fields is not found",
                    "<unknown>",
                );
                return;
            };
            // <P_D, P_D_Error, P_S, P_S_Value, W_D_Deserializer_D, W_D_Error_Error,
            // W_S_DeserializeSeed_S> of `deserialize_flat_identifier<'de, D: Deserializer<'de>,
            // S: DeserializeSeed<'de>>`, from those of `deserialize<__D: Deserializer<'de>>`
            let seed_ty = hir::Adt::Struct(seed).ty(self.db);
            let witness = self.witness_cs(&super::witness::WitnessGoal::new(seed_trait, vec![seed_ty.clone()]));
            let seed_cs = self.rust_type_to_cs(&seed_ty);
            let mut args = tp_names.clone();
            args.splice(2..2, [seed_cs.clone(), self.rust_type_to_cs(&other)]);
            args.push(witness);
            out.wln(format!(
                "=> crt_R2csSerde.m_DeserializeFlatIdentifier{}({deserializer}, s_identifier_names, s_identifier_indexes, {seed_cs}.m_New());",
                self.format_generics(&args),
            ));
            out.dedent();
            out.blank_line();
            return;
        }
        out.wln(format!(
            "=> crt_R2csSerde.m_DeserializeIdentifier{}({deserializer}, s_identifier_names, s_identifier_indexes, {}u, {}u, {});",
            self.format_generics(&tp_names),
            identifier.count,
            identifier.fallthrough.unwrap_or(u32::MAX),
            identifier.is_variant,
        ));
        out.dedent();
        out.blank_line();
    }

    fn cs_body(&self, f: hir::Function, impl_: Option<Impl>) -> Option<String> {
        crate::codegen::item_exclusion::r2cs_cs(f, self.db).or_else(|| self.exception_fmt_body(f, impl_))
    }

    /// The body of `r2cs_cs`: an expression, or a block of statements (`{{ ..; }}`).
    fn emit_cs_body(&self, out: &mut Code, f: hir::Function, body: &str, cs_type: CsFunctionType) {
        let body = self.cs_body_expr(f, body, cs_type);
        out.wln("");
        out.indent();
        if body.starts_with('{') {
            out.wln(body);
        } else {
            out.w("=> ").w(body).wln(";");
        }
        out.dedent();
        out.blank_line();
    }

    /// The C# expression of `r2cs_cs = "..."`, with `{name}` replaced by the C# name of the
    /// parameter (`{self}` for the receiver) and `{{` / `}}` by a brace. That of an async function
    /// is the `RustTask<T>` it returns (the method is not `async`; it is with a block).
    fn cs_body_expr(&self, f: hir::Function, body: &str, cs_type: CsFunctionType) -> String {
        let db = self.db;
        let this = match cs_type {
            CsFunctionType::Normal => "this",
            _ => "self",
        };
        let params = f.params_without_self(db);
        let mut out = String::new();
        let mut chars = body.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '{' if chars.peek() == Some(&'{') => {
                    chars.next();
                    out.push('{');
                }
                '}' if chars.peek() == Some(&'}') => {
                    chars.next();
                    out.push('}');
                }
                '{' => {
                    let name = chars.by_ref().take_while(|&c| c != '}').collect::<String>();
                    if name == "self" && f.has_self_param(db) {
                        out.push_str(this);
                    } else if (params.iter()).any(|p| p.name(db).is_some_and(|n| n.as_str() == name)) {
                        out.push_str(&names::local_name(&name, 0));
                    } else {
                        crate::codegen::diagnostics::error(
                            "r2cs_unsupported_cs_body",
                            format!("`{{{name}}}` of `r2cs_cs` is not a parameter"),
                            f.name(db).as_str(),
                        );
                        out.push_str("r2cs_unsupported_cs_body");
                    }
                }
                c => out.push(c),
            }
        }
        out
    }

    pub fn emit_function_signature(
        &self,
        out: &mut Code,
        f: hir::Function,
        additional_modifier: &str,
        function_type: CsFunctionType,
        instanciate: Option<(&[hir::Type<'db>], hir::GenericDef)>,
    ) {
        let db = self.db;

        let (mut tp_names, mut constraints) = self.generic_def_params_cs(f.into());
        if let Some((name, constraint)) = self.next_signature_generic.borrow_mut().take() {
            tp_names.insert(0, name);
            constraints.insert(0, constraint);
        }
        let delegate_impl = self.delegate_impl.borrow_mut().take();
        if let Some(d) = &delegate_impl {
            tp_names.splice(0..0, d.type_params.iter().cloned());
            constraints.splice(0..0, d.constraints.iter().cloned());
        }
        let generics = self.format_generics(&tp_names);

        let ret_ty = self.emitted_ret_ty(f);
        // the bounds of the function's own parameters are not in the environment of the impl it is
        // instantiated into (`V::Value` of `V: Visitor<Value = Content>`)
        let ret_ty = if instanciate.is_some() { ret_ty.normalize_in_own_env(db) } else { ret_ty };
        let ret_ty = ret_ty
            .try_instantiate(db, instanciate.map(|x| x.0))
            .try_with_owner(instanciate.map(|x| x.1));
        let mut cs_ret = self.cs_ret_type(f, &ret_ty);
        let mut out_param = None;
        if self.next_signature_try_pattern.replace(false)
            && let Some((_, args)) = ret_ty.as_adt_with_args()
            && let Some(Some(value)) = args.into_iter().next()
        {
            cs_ret = "bool".to_string();
            out_param = Some(format!("out {} r2cs_value", self.rust_type_to_cs(&value)));
        }
        let mut m_name = delegate_impl.as_ref().map_or_else(|| self.function_name(f), |d| d.name.clone());
        if self.next_signature_ok_variant.replace(false) {
            cs_ret = self.option_cs(&ret_ty);
            m_name = m_name.replacen("m_", "m_Ok", 1);
        }
        let has_self = f.has_self_param(db);
        let is_static = match function_type {
            CsFunctionType::Normal => !has_self,
            CsFunctionType::TraitDefaultImpl => true,
            CsFunctionType::Witness => false,
            CsFunctionType::Extension => true,
        };
        let is_static_kw = if is_static { "static " } else { "" };
        let mut params = self.build_param_list(f, function_type, instanciate);
        for delegate in delegate_impl.iter().flat_map(|d| &d.params) {
            if !params.is_empty() {
                params.push_str(", ");
            }
            params.push_str(delegate);
        }
        if let Some(out_param) = out_param {
            if !params.is_empty() {
                params.push_str(", ");
            }
            params.push_str(&out_param);
        }

        write!(
            out,
            "public {is_static_kw}{additional_modifier}{cs_ret} {m_name}{generics}({params})",
        );
        out.indent();
        for constraint in constraints {
            out.wln("");
            out.w("where ").w(constraint);
        }
        out.dedent();
    }

    /// The items in the body of a function: emitted after the type if it is in one (see
    /// `hoist_locals`).
    pub fn deferred_of_function(&self, out: &mut Code, deferred: &[ItemInBody], parent: hir::Module) {
        match &mut *self.hoisted_locals.borrow_mut() {
            Some(hoisted) => {
                if !deferred.is_empty() {
                    hoisted.push((deferred.to_vec(), parent));
                }
                return;
            }
            None => {}
        }
        self.deferred(out, deferred, parent);
    }

    pub(super) fn deferred(&self, out: &mut Code, deferred: &[ItemInBody], parent: hir::Module) {
        struct BlockModule {
            module: hir::Module,
            children: Vec<BlockModule>,
            items: Vec<ItemInBody>,
        }

        let mut root = BlockModule {
            module: parent,
            children: vec![],
            items: vec![],
        };

        let mut module_path = vec![];
        for item in deferred {
            module_path.clear();
            let hir::ItemContainer::Module(mut mod_) = item.container(self.db) else {
                panic!("deferred item is not a module");
            };
            while {
                module_path.push(mod_);
                mod_ = mod_.parent(self.db).unwrap();
                mod_ != parent
            } {}
            module_path.reverse();

            let mut path = &mut root;

            assert_eq!(path.module, parent);

            for &module in &module_path {
                let index = path
                    .children
                    .iter()
                    .position(|x| x.module == module)
                    .unwrap_or_else(|| {
                        path.children.push(BlockModule {
                            module,
                            children: vec![],
                            items: vec![],
                        });
                        path.children.len() - 1
                    });
                path = &mut path.children[index];
            }

            path.items.push(item.clone());
        }

        assert!(root.items.is_empty());

        if root.children.is_empty() {
            return;
        }

        let mut adt_impls = HashMap::<_, Vec<_>>::default();
        let all_impls = deferred.iter().flat_map(|item| match item {
            &ItemInBody::Impl(impl_) => vec![impl_],
            ItemInBody::Adt(adt) => adt.module(self.db).impl_defs(self.db),
            _ => vec![],
        });
        for impl_ in all_impls {
            let self_ty = impl_.self_ty(self.db);
            //eprintln!("impl: {:?}", self_ty);
            if let Some(adt) = self_ty.as_adt() {
                //eprintln!("impl for {:?}", adt);
                let impls = adt_impls.entry(adt).or_default();
                if !impls.contains(&impl_) {
                    impls.push(impl_);
                }
            }
        }

        out.wln("// function local items");
        for module in root.children {
            emit_module(self, out, &module, &adt_impls);
        }

        fn emit_module(
            this: &CodeGenerator,
            out: &mut Code,
            module: &BlockModule,
            adt_impls: &HashMap<hir::Adt, Vec<hir::Impl>>,
        ) {
            let module_name = this.mod_simple_name(module.module);
            out.wln(format!("public static partial class {} {{", module_name,));
            out.indent();
            for item in &module.items {
                match item {
                    &ItemInBody::Function(f) => {
                        this.emit_function(out, f, None);
                    }
                    &ItemInBody::Adt(adt) => {
                        let impls = adt_impls.get(&adt).map(Vec::as_slice).unwrap_or(&[]);
                        this.emit_adt_with_impls(out, adt, impls);
                        // the impls of witness traits that are not items of the body: those of
                        // `#[derive]`
                        for &impl_ in impls {
                            let in_body = (module.items.iter())
                                .any(|item| matches!(item, &ItemInBody::Impl(i) if i == impl_));
                            if !in_body && this.is_witness_impl(impl_) {
                                this.emit_witness_impl(out, impl_);
                            }
                        }
                    }
                    &ItemInBody::Const(c) => {
                        this.emit_const(out, c);
                    }
                    &ItemInBody::Static(s) => {
                        this.emit_static(out, s);
                    }
                    &ItemInBody::Trait(t) => {
                        this.emit_trait(out, t);
                    }
                    &ItemInBody::Impl(impl_) => {
                        if this.is_witness_impl(impl_) {
                            this.emit_witness_impl(out, impl_);
                        }
                    }
                    ItemInBody::EirStatic(s) => {
                        this.emit_eir_static(out, s);
                    }
                }
            }
            for child in &module.children {
                emit_module(this, out, child, adt_impls);
            }
            out.dedent();
            out.wln("}");
        }
    }

    /// The declaration that decides how the function returns in C#: the method of the trait, for a
    /// method of an impl of a trait.
    fn declared_function(&self, f: hir::Function) -> hir::Function {
        let db = self.db;
        let ItemContainer::Impl(impl_) = f.container(db) else { return f };
        (impl_.trait_(db).into_iter())
            .flat_map(|t| t.items(db))
            .filter_map(|x| variant_or_none!(x, hir::AssocItem::Function))
            .find(|method| method.name(db) == f.name(db))
            .unwrap_or(f)
    }

    /// Whether the function throws its errors in C#: its declared return type is `Result<T, E>`
    /// (or it is async, or returns a future, of one), and the C# function returns the `T`. The
    /// methods of `Result` itself are not such functions. See `transformer::results`.
    pub fn throws(&self, f: hir::Function) -> bool {
        if let Some(&throws) = self.throwing_functions.borrow().get(&f) {
            return throws;
        }
        let db = self.db;
        let declared = self.declared_function(f);
        let of_result = matches!(declared.container(db), ItemContainer::Impl(impl_)
            if impl_.trait_(db).is_none() && self.ok_type(&impl_.self_ty(db)).is_some());
        let throws = !of_result && self.returned_result(declared).is_some();
        self.throwing_functions.borrow_mut().insert(f, throws);
        throws
    }

    /// The `Result` type that the function (or the future it returns) gives.
    fn returned_result(&self, f: hir::Function) -> Option<hir::Type<'db>> {
        let db = self.db;
        let ty = f.async_ret_type(db).unwrap_or_else(|| f.ret_ty(db));
        if self.ok_type(&ty).is_some() {
            return Some(ty);
        }
        // not a type parameter whose future is given by the caller
        if f.is_async(db) || ty.as_type_param(db).is_some() {
            return None;
        }
        // `future_output` leaves the output of `impl Future<Output = Result<impl Trait, E>>` as the
        // projection
        let is_result = |output: &hir::Type<'db>| self.ok_type(output).is_some();
        (ty.clone().future_output(db)).filter(is_result).or_else(|| {
            let is_future = (ty.as_impl_traits_with_params(db).into_iter().flatten())
                .any(|(trait_, _)| Some(trait_) == self.lang_items.Future());
            let output = is_future.then(|| ty.normalize_assoc(db, &[], self.lang_items.FutureOutput()?))??;
            Some(output.resolve_associated_type(db)).filter(is_result)
        })
    }

    /// Whether the function throws, and returns a task that is not made by an `async fn`.
    pub fn throws_in_returned_task(&self, f: hir::Function) -> bool {
        self.throws(f) && !f.is_async(self.db) && self.ok_type(&f.ret_ty(self.db)).is_none()
    }

    /// `T` of `Result<T, E>`.
    pub fn ok_type(&self, ty: &hir::Type<'db>) -> Option<hir::Type<'db>> {
        Some(self.result_args(ty)?.0)
    }

    /// `T` and `E` of `Result<T, E>`.
    pub fn result_args(&self, ty: &hir::Type<'db>) -> Option<(hir::Type<'db>, hir::Type<'db>)> {
        let (adt, args) = ty.as_adt_with_args()?;
        if Some(adt) != self.lang_items.Result().map(Into::into) {
            return None;
        }
        let mut args = args.into_iter();
        Some((args.next()??, args.next()??))
    }

    /// The type of the values that the function returns in C#: of the output if it is async, and of
    /// the `Ok` if it throws the errors.
    pub fn emitted_ret_ty(&self, f: hir::Function) -> hir::Type<'db> {
        if self.throws(f)
            && let Some(result) = self.returned_result(f)
        {
            return self.ok_type(&result).unwrap();
        }
        f.async_ret_type(self.db).unwrap_or_else(|| f.ret_ty(self.db))
    }

    /// Whether the function returns `()` where the method of the trait it implements returns a type
    /// parameter or an associated type: the C# function returns the `ValueTuple`, not `void`.
    pub fn returns_unit_value(&self, f: hir::Function) -> bool {
        // (the type may be an unnormalized projection such as `Self::Value`)
        !self.emitted_ret_ty(self.declared_function(f)).is_unit()
            && self.rust_type_to_cs(&self.emitted_ret_ty(f)) == "global::System.ValueTuple"
    }

    /// The C# return type of the function, whose [`Self::emitted_ret_ty`] is instantiated to
    /// `ret_ty`.
    fn cs_ret_type(&self, f: hir::Function, ret_ty: &hir::Type<'db>) -> String {
        if f.is_async(self.db) || self.throws_in_returned_task(f) {
            format!("r2CsRuntime.RustTask<{}>", self.rust_type_to_cs(ret_ty))
        } else if ret_ty.is_never() || self.emitted_ret_ty(self.declared_function(f)).is_unit() {
            "void".to_string()
        } else {
            self.rust_type_to_cs(ret_ty)
        }
    }

    fn build_param_list(
        &self,
        f: hir::Function,
        function_type: CsFunctionType,
        instanciate: Option<(&[Type<'db>], hir::GenericDef)>,
    ) -> String {
        let values = self.build_value_param_list(f, function_type, instanciate);
        let delegates = self.delegate_params(&self.witness_goals(f.into(), &[], &[]));
        (std::iter::once(values).chain(delegates)).filter(|x| !x.is_empty()).join(", ")
    }

    fn build_value_param_list(
        &self,
        f: hir::Function,
        function_type: CsFunctionType,
        instanciate: Option<(&[Type<'db>], hir::GenericDef)>,
    ) -> String {
        let db = self.db;

        let params = f.params_without_self(db);
        let params = params.iter().enumerate().map(|(i, param)| {
            let cs_ty = if let Some((generics, krate)) = instanciate {
                (self.instantiated_special_param_cs(param.ty(), generics, krate)).unwrap_or_else(
                    || {
                        let ty = param.ty().normalize_in_own_env(db);
                        self.rust_type_to_cs(&ty.instantiate(self.db, generics).with_owner(krate))
                    },
                )
            } else {
                self.rust_type_to_cs(param.ty())
            };

            let p_name = param
                .name(db)
                .map(|n| names::local_name(n.as_str(), 0))
                .unwrap_or_else(|| format!("p_{}", i));
            format!("{} {}", cs_ty, p_name)
        });
        let witness_trait_default = matches!(function_type, CsFunctionType::TraitDefaultImpl)
            && matches!(f.container(db), hir::ItemContainer::Trait(t) if self.is_witness_trait(t));
        let this_kw = match function_type {
            CsFunctionType::Extension if self.takes_ref_string(f) => "ref ",
            CsFunctionType::Extension if self.string_adt_of_method(f).is_none() => "this ",
            _ => "",
        };
        let explicit_self = (matches!(function_type, CsFunctionType::Witness | CsFunctionType::Extension)
            || witness_trait_default)
            .then(|| f.self_param(db))
            .flatten()
            .map(|self_param| {
                let ty = self_param.ty(db);
                let ty = match instanciate {
                    Some((generics, owner)) => ty.instantiate(db, generics).with_owner(owner),
                    None => ty,
                };
                // `P_Self` of the interface: `&mut self` of a trait-first type would be its
                // interface
                let ty = ty.as_reference().map_or(ty.clone(), |(inner, _)| inner);
                format!("{this_kw}{} self", self.rust_type_to_cs(&ty))
            });
        explicit_self
            .into_iter()
            .chain(
        (matches!(function_type, CsFunctionType::TraitDefaultImpl)
            && !witness_trait_default
            && f.has_self_param(db))
            .then(|| {
                let hir::ItemContainer::Trait(trait_) = f.container(db) else {
                    unreachable!()
                };

                let (all_params, _) = self.generic_def_params_cs(trait_.into());

                format!(
                    "{} self",
                    generic_args(self.trait_itf_cs(trait_), all_params)
                )
            }),
            )
            .chain(params)
            .join(", ")
    }

    pub(crate) fn format_generics(&self, tp_names: &[String]) -> String {
        if tp_names.is_empty() {
            String::new()
        } else {
            format!("<{}>", tp_names.join(", "))
        }
    }
}

impl<'db> CodeGenerator<'db> {
    #[tracing::instrument(skip(self, out), fields(const = %c.debug_display(self.db)))]
    /// A const of a witness impl: the method that the interface of the trait declares (`T c_X();`).
    pub fn emit_witness_const(&self, out: &mut Code, c: hir::Const) {
        let db = self.db;
        let source = self.eir_sem.source(c).unwrap();
        let ty = self.rust_type_to_cs(&c.ty(db));
        let name = names::const_name(c.name(db).unwrap().as_str());

        let eir_fn = self.eir_sem.lower(source.value.body().unwrap());
        let mut emitter = EirEmitter::new(self, false, CsFunctionType::Normal);
        let expr = emitter.emit_expr(eir_fn);

        out.w("public ").w(ty).w(" ").w(name).w("() => ").w(expr).wln(";");

        self.deferred(out, emitter.deferred(), c.module(self.db));
    }

    pub fn emit_const(&self, out: &mut Code, c: hir::Const) {
        let db = self.db;

        let source = self.eir_sem.source(c).unwrap();

        let Some(name) = c.name(db) else {
            // `const _: () = { .. };`: only the items in the block (the impls of serde_derive's
            // expansions), as nothing reads the value
            let eir_fn = self.eir_sem.lower(source.value.body().unwrap());
            let mut emitter = EirEmitter::new(self, false, CsFunctionType::Normal);
            emitter.emit_expr_as_stmt(&mut Code::new(), eir_fn);
            self.deferred(out, emitter.deferred(), c.module(self.db));
            return;
        };
        let ty = self.rust_type_to_cs(&c.ty(db));
        let name = names::const_name(name.as_str());

        // a C# constant: read as a literal (no field load), and an array of them (`static ESCAPE:
        // [u8; 256]` of serde_json) is initialized from data instead of an element at a time
        if let Some(literal) = self.const_literal(c) {
            out.w("public const ").w(ty).w(" ").w(name).w(" = ").w(literal).wln(";");
            return;
        }

        let eir_fn = self.eir_sem.lower(source.value.body().unwrap());
        let mut emitter = EirEmitter::new(self, false, CsFunctionType::Normal);
        let expr = emitter.emit_expr(eir_fn);

        out.w("public static readonly ")
            .w(ty)
            .w(" ")
            .w(name)
            .w(" = ")
            .w(expr)
            .wln(";");

        self.deferred(out, emitter.deferred(), c.module(self.db));
    }

    /// The C# literal of the value of a const of an integer, `bool` or float type, if it can be a
    /// C# `const`: not `i128` / `u128` (structs in C#), a `nint` / `nuint` out of the range of 32
    /// bits (the C# compiler does not know their size), or a float that is not finite.
    fn const_literal(&self, c: hir::Const) -> Option<String> {
        let db = self.db;
        let builtin = c.ty(db).as_builtin()?;
        let value = c.eval_value(db).ok()?;
        Some(match (builtin.name().as_str(), value.kind()) {
            ("bool", ConstValueKind::Bool(b)) => b.to_string(),
            ("i8" | "i16" | "i32" | "i64", ConstValueKind::Int(v)) => v.to_string(),
            ("isize", ConstValueKind::Int(v)) if i32::try_from(v).is_ok() => v.to_string(),
            ("u8" | "u16" | "u32" | "u64", ConstValueKind::Uint(v)) => v.to_string(),
            ("usize", ConstValueKind::Uint(v)) if u32::try_from(v).is_ok_and(|v| !self.int_sizes || i32::try_from(v).is_ok()) => v.to_string(),
            ("f32", ConstValueKind::F32(v)) if v.is_finite() => format!("{v:?}f"),
            ("f64", ConstValueKind::F64(v)) if v.is_finite() => format!("{v:?}"),
            _ => return None,
        })
    }

    #[tracing::instrument(skip(self, out), fields(const = %s.debug_display(self.db)))]
    pub fn emit_static(&self, out: &mut Code, s: hir::Static) {
        let db = self.db;

        let source = self.eir_sem.source(s).unwrap();

        let ty = self.rust_type_to_cs(&s.ty(db));
        let name = s.name(db);
        let name = names::static_name(name.as_str());

        let eir_fn = self.eir_sem.lower(source.value.body().unwrap());
        let mut emitter = EirEmitter::new(self, false, CsFunctionType::Normal);
        let expr = emitter.emit_expr(eir_fn);

        out.w("public static readonly ")
            .w(ty)
            .w(" ")
            .w(name)
            .w(" = ")
            .w(expr)
            .wln(";");

        self.deferred(out, emitter.deferred(), s.module(self.db));
    }

    #[tracing::instrument(skip(self, out, s))]
    pub fn emit_eir_static(&self, out: &mut Code, s: &crate::codegen::body::EirStatic) {
        let ty = self.rust_type_to_cs(&self.eir_sem.resolve_type(s.node.ty()).unwrap());
        let name = names::static_name(s.node.name().text());

        let mut emitter = EirEmitter::new(self, false, CsFunctionType::Normal);
        let expr = emitter.emit_expr(s.node.body().clone());

        out.w("public static readonly ")
            .w(ty)
            .w(" ")
            .w(name)
            .w(" = ")
            .w(expr)
            .wln(";");

        self.deferred(out, emitter.deferred(), s.module);
    }
}

#[derive(Debug, Copy, Clone)]
pub enum CsFunctionType {
    Normal,
    TraitDefaultImpl,
    /// A function of a witness trait or of its impl: an instance method of the interface or of the
    /// witness struct, with `self` as its first parameter.
    Witness,
    /// A method with `self` of an inherent impl on concrete arguments of the ADT: a static
    /// extension method, with `this` and `self` as its first parameter (see
    /// `is_concrete_inherent_impl`).
    Extension,
}
