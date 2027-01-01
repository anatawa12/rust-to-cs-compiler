//! Witnesses: how trait bounds are represented in C#.
//!
//! A trait is a C# interface whose methods take `self` as their first parameter, and an impl
//! block is a struct implementing it (the witness of the impl). A trait bound `T: Trait` is a
//! type parameter `W_T_Trait : struct, t_Trait<P_T, ..>` next to `P_T`, and a call of a trait
//! method is `default(W).m_Method(self, ..)`, with `W` the witness type parameter or the struct
//! of the impl that proves the bound.
//!
//! The other traits stay as they were (legacy traits): the C# types implement their interfaces,
//! and their bounds are interface constraints. Those are
//! - the traits of core / alloc / std,
//! - the traits whose values implement an interface (see `is_value_interface_trait`): trait-first
//!   and disposable traits, and the traits erased to C# types (Fn*, Future, Iterator, Stream, the
//!   io traits of futures, ...), and their extension traits (`Itertools: Iterator`),
//! - the traits of r2cs_native modules, marker traits, and a few traits not supported yet.
//!
//! `dyn Trait` of a witness trait is `d_Trait<..>`, an interface whose methods take no `self`.
//! A value coerced to it is wrapped with its witness in `d_Trait<..>.Of<P_Self, W>`, and
//! `Impl_Trait_for_Dyn_Trait<..>` is the witness of `dyn Trait` itself.
//!
//! TODO: witnesses for the traits of std, which needs the hand-written runtime to provide witness
//! structs.

use crate::codegen::CodeGenerator;
use crate::codegen::simple_extensions::*;
use crate::codegen::ty::{generic_types, ignored_trait};
use hir::{HasContainer, HasCrate};
use ra_internal::*;
use std::collections::HashSet;

/// A trait obligation `args[0]: trait_<args[1..]>`.
#[derive(Clone, Debug)]
pub struct WitnessGoal<'db> {
    pub trait_: hir::Trait,
    pub args: Vec<hir::Type<'db>>,
}

impl<'db> WitnessGoal<'db> {
    pub fn new(trait_: hir::Trait, args: Vec<hir::Type<'db>>) -> Self {
        Self { trait_, args }
    }

    pub fn self_ty(&self) -> &hir::Type<'db> {
        &self.args[0]
    }

    pub fn instantiate(&self, db: &'db dyn hir::db::HirDatabase, generics: &[hir::Type<'db>]) -> Self {
        Self {
            trait_: self.trait_,
            args: (self.args.iter()).map(|x| x.instantiate(db, generics)).collect(),
        }
    }
}

impl<'db> CodeGenerator<'db> {
    /// Whether the bounds of the trait are passed as witnesses (see the module documentation).
    pub fn is_witness_trait(&self, trait_: hir::Trait) -> bool {
        let db = self.db;
        // the traits of core / alloc / std are implemented as interfaces by the hand-written
        // runtime. They are named by the C# crate name, which is the same for the real crates and
        // for exstd.
        // TODO: make them all witnesses, with the runtime rewritten (see `is_std_witness_trait`)
        if matches!(
            self.crate_cs_name(trait_.krate(db)).as_str(),
            "crt_Core" | "crt_Alloc" | "crt_Std"
        ) && !self.is_std_witness_trait(trait_)
        {
            return false;
        }
        // a trait in a hand-written module keeps the representation of the hand-written C#
        let mut module = Some(trait_.module(db));
        while let Some(m) = module {
            if crate::codegen::item_exclusion::is_r2cs_native(m, db) {
                return false;
            }
            module = m.parent(db);
        }
        if ignored_trait(trait_, db) || self.is_value_interface_trait(trait_) {
            return false;
        }
        // an extension trait of such a trait (e.g. `Itertools: Iterator`, `StreamExt: Stream`) is
        // implemented by a blanket impl over it, and its methods are hand-written on the interface
        if self.has_value_interface_super_trait(trait_, &mut HashSet::new()) {
            return false;
        }
        // a marker trait (e.g. `Eq`): nothing to call, its supertraits have their own witnesses.
        // One with a witness supertrait (`DeserializeOwned: for<'de> Deserialize<'de>`) is a
        // witness too: an interface would extend the witness interface.
        !trait_.items(db).iter().all(|x| x.as_type_alias().is_some())
            || self.has_witness_super_trait(trait_)
    }

    /// Whether the trait of core / alloc / std (of the real crates or of exstd) is already a witness
    /// trait. They are moved to witnesses one by one, with the hand-written runtime.
    /// - `io::Write`: `Vec<u8>` implements it, which a C# class `s_Vec<P_T>` cannot implement as an
    ///   interface only for `byte`.
    /// - `Clone`.
    /// - `PartialEq`, `Eq`, `PartialOrd` and `Ord`.
    /// - `FromIterator` and `Extend`.
    /// - `Hash`, `Hasher`, `BuildHasher`, `Borrow` and `BorrowMut`.
    /// - `Default`, `From`, `Into`, `TryFrom`, `TryInto` and `FromStr`.
    fn is_std_witness_trait(&self, trait_: hir::Trait) -> bool {
        let db = self.db;
        let module = trait_.module(db);
        let path = (module.path_to_root(db).into_iter().rev())
            .filter_map(|m| m.name(db))
            .map(|n| n.as_str().to_owned())
            .collect::<Vec<_>>();
        let path = path.iter().map(|x| x.as_str()).collect::<Vec<_>>();
        let name = trait_.name(db);
        matches!(
            (self.crate_cs_name(trait_.krate(db)).as_str(), &path[..], name.as_str()),
            ("crt_Core", ["io", "write"], "Write")
                | ("crt_Core", ["clone"], "Clone")
                | ("crt_Core", ["cmp"], "PartialEq" | "Eq" | "PartialOrd" | "Ord")
                | ("crt_Core", ["iter", "traits", "collect"], "FromIterator" | "Extend")
                | ("crt_Core", ["hash"], "Hash" | "Hasher" | "BuildHasher")
                | ("crt_Core", ["borrow"], "Borrow" | "BorrowMut")
                | ("crt_Core", ["default"], "Default")
                | ("crt_Core", ["ops", "index"], "Index" | "IndexMut")
                | ("crt_Core", ["ops", "deref"], "Deref" | "DerefMut")
                | ("crt_Core", ["convert"], "From" | "Into" | "TryFrom" | "TryInto" | "AsRef" | "AsMut")
                | ("crt_Core", ["str", "traits"], "FromStr")
                | ("crt_Core", ["fmt"], "Display" | "Debug" | "Write")
                | ("crt_Core", ["error"], "Error")
                | ("crt_Alloc", ["string"], "ToString")
                | ("crt_Alloc", ["borrow"], "ToOwned")
        )
    }

    /// The name of a comparison trait of core (`PartialEq`, `Eq`, `PartialOrd` or `Ord`), of the
    /// real core or of excore (whose impls are of its own traits).
    pub fn core_cmp_trait_name(&self, trait_: hir::Trait) -> Option<&'static str> {
        let db = self.db;
        if self.crate_cs_name(trait_.krate(db)) != "crt_Core" {
            return None;
        }
        let module = trait_.module(db);
        if module.name(db).is_none_or(|name| name.as_str() != "cmp")
            || module.parent(db).is_none_or(|parent| parent.parent(db).is_some())
        {
            return None;
        }
        ["PartialEq", "Eq", "PartialOrd", "Ord"]
            .into_iter()
            .find(|&name| trait_.name(db).as_str() == name)
    }

    /// Whether the trait is `Hash` of core, of the real core or of excore.
    pub fn is_core_hash_trait(&self, trait_: hir::Trait) -> bool {
        let db = self.db;
        let module = trait_.module(db);
        self.crate_cs_name(trait_.krate(db)) == "crt_Core"
            && trait_.name(db).as_str() == "Hash"
            && module.name(db).is_some_and(|name| name.as_str() == "hash")
            && module.parent(db).is_some_and(|parent| parent.parent(db).is_none())
    }

    /// Whether the trait is `Display` of core, of the real core or of excore.
    pub fn is_core_display_trait(&self, trait_: hir::Trait) -> bool {
        let db = self.db;
        let module = trait_.module(db);
        self.crate_cs_name(trait_.krate(db)) == "crt_Core"
            && trait_.name(db).as_str() == "Display"
            && module.name(db).is_some_and(|name| name.as_str() == "fmt")
            && module.parent(db).is_some_and(|parent| parent.parent(db).is_none())
    }

    /// Whether the trait is `Deref` of core (of the real core or of excore).
    pub fn is_core_deref_trait(&self, trait_: hir::Trait) -> bool {
        self.lang_items.Deref() == Some(trait_)
            || self.trait_qualified_name(trait_) == "Core_Ops_Deref_Deref"
    }

    /// The name of `FromIterator` or `Extend` of core, of the real core or of excore.
    pub fn core_iter_trait_name(&self, trait_: hir::Trait) -> Option<&'static str> {
        let db = self.db;
        if self.crate_cs_name(trait_.krate(db)) != "crt_Core" {
            return None;
        }
        let module = trait_.module(db);
        let path = (module.path_to_root(db).into_iter().rev())
            .filter_map(|m| m.name(db))
            .map(|n| n.as_str().to_owned())
            .collect::<Vec<_>>();
        if path != ["iter", "traits", "collect"] {
            return None;
        }
        ["FromIterator", "Extend"]
            .into_iter()
            .find(|&name| trait_.name(db).as_str() == name)
    }

    /// Whether a supertrait of the trait is a witness trait.
    fn has_witness_super_trait(&self, trait_: hir::Trait) -> bool {
        let db = self.db;
        let self_param = generic_types(&hir::GenericDef::from(trait_).params0(db)).next().unwrap();
        (self_param.trait_bounds_with_args(db).into_iter())
            .any(|(super_trait, _)| super_trait != trait_ && self.is_witness_trait(super_trait))
    }

    /// Whether the trait is represented by an interface that its values implement: trait-first
    /// traits, disposable traits (disposed through the interface) and the traits erased to C# types
    /// or whose interfaces are hand-written in the runtime (Stream and the io traits of futures).
    fn is_value_interface_trait(&self, trait_: hir::Trait) -> bool {
        self.trait_first_traits.contains(&trait_)
            || self.disposable_traits.contains(&trait_)
            || self.is_erased_trait(trait_)
    }

    /// Whether the values of the trait are erased to a C# type (`Fn*` to delegates, iterators to
    /// `IEnumerator`, …).
    fn is_erased_trait(&self, trait_: hir::Trait) -> bool {
        let lang_items = self.lang_items;
        let erased = [
            lang_items.Fn(),
            lang_items.FnMut(),
            lang_items.FnOnce(),
            lang_items.Future(),
            lang_items.IntoFuture(),
            lang_items.Iterator(),
            lang_items.IntoIterator(),
            lang_items.DoubleEndedIterator(),
            lang_items.ExactSizeIterator(),
            lang_items.Stream(),
            lang_items.AsyncWrite(),
            lang_items.AsyncSeek(),
            lang_items.AsyncBufRead(),
        ];
        erased.contains(&Some(trait_))
    }

    /// The type that hand-written methods of an erased trait (one whose values are C# types, such
    /// as `Iterator` or `Stream`) take as their first type parameter when they also take witnesses:
    /// `Item` of an iterator or a stream, `Output` of a future, and `Ok` and `Error` of a stream
    /// of results (`TryStreamExt`, whose methods take closures of `Ok`). The methods are classic
    /// static extension methods, whose type arguments are all given once one is (the receiver's
    /// type argument of `IEnumerator<T>` cannot be inferred then).
    pub fn erased_receiver_type_args(
        &self,
        trait_: hir::Trait,
        self_ty: &hir::Type<'db>,
    ) -> Option<Vec<hir::Type<'db>>> {
        let db = self.db;
        let lang_items = self.lang_items;
        if self.is_witness_trait(trait_)
            || (!self.is_erased_trait(trait_)
                && (self.trait_first_traits.contains(&trait_)
                    || self.disposable_traits.contains(&trait_)))
        {
            return None;
        }
        let alias_of = |trait_: Option<hir::Trait>, name: &str| {
            trait_.and_then(|trait_| {
                trait_.items(db).into_iter().find_map(|item| match item {
                    hir::AssocItem::TypeAlias(alias) if alias.name(db).as_str() == name => Some(alias),
                    _ => None,
                })
            })
        };
        // `TryStream` before its supertrait `Stream`
        let roots = [
            (lang_items.Iterator(), vec![lang_items.IteratorItem()]),
            (lang_items.TryStream(), vec![alias_of(lang_items.TryStream(), "Ok"), alias_of(lang_items.TryStream(), "Error")]),
            (lang_items.Stream(), vec![alias_of(lang_items.Stream(), "Item")]),
            (lang_items.Future(), vec![lang_items.FutureOutput()]),
        ];
        // the trait and its supertraits, nearest first
        let mut visited = HashSet::from([trait_]);
        let mut queue = std::collections::VecDeque::from([trait_]);
        while let Some(current) = queue.pop_front() {
            if let Some((_, aliases)) = roots.iter().find(|(root, _)| *root == Some(current)) {
                return (aliases.iter())
                    .map(|alias| self_ty.normalize_assoc(db, &[], (*alias)?))
                    .collect();
            }
            let Some(self_param) =
                generic_types(&hir::GenericDef::from(current).params0(db)).next()
            else {
                continue;
            };
            for (super_trait, _) in self_param.trait_bounds_with_args(db) {
                if visited.insert(super_trait) {
                    queue.push_back(super_trait);
                }
            }
        }
        None
    }

    fn has_value_interface_super_trait(
        &self,
        trait_: hir::Trait,
        visited: &mut HashSet<hir::Trait>,
    ) -> bool {
        let db = self.db;
        let Some(self_param) = generic_types(&hir::GenericDef::from(trait_).params0(db)).next()
        else {
            return false;
        };
        (self_param.trait_bounds_with_args(db).into_iter())
            .map(|(super_trait, _)| super_trait)
            .filter(|&super_trait| super_trait != trait_)
            .any(|super_trait| {
                visited.insert(super_trait)
                    && (self.is_value_interface_trait(super_trait)
                        || self.has_value_interface_super_trait(super_trait, visited))
            })
    }

    /// The bounds that are interface constraints in C#: the legacy traits of the bounds, and those
    /// of the supertraits of the witness traits.
    /// A trait of a transpiled crate without items or supertraits (`private::Sealed` of
    /// serde_json, implemented by `usize` and `str`): it has nothing to call, and the C#
    /// interface of a value cannot be implemented by those types, so its bounds are dropped.
    fn is_empty_marker_trait(&self, trait_: hir::Trait) -> bool {
        let db = self.db;
        !matches!(
            self.crate_cs_name(trait_.krate(db)).as_str(),
            "crt_Core" | "crt_Alloc" | "crt_Std"
        ) && !self.is_witness_trait(trait_)
            && !self.is_value_interface_trait(trait_)
            && trait_.items(db).is_empty()
            && generic_types(&hir::GenericDef::from(trait_).params0(db))
                .next()
                .is_none_or(|self_param| {
                    (self_param.trait_bounds_with_args(db).into_iter())
                        .all(|(t, _)| t == trait_ || ignored_trait(t, db))
                })
    }

    pub fn legacy_bounds(
        &self,
        bounds: impl IntoIterator<Item = (hir::Trait, Vec<hir::Type<'db>>)>,
    ) -> Vec<(hir::Trait, Vec<hir::Type<'db>>)> {
        let mut result = vec![];
        let mut stack = bounds.into_iter().collect::<Vec<_>>();
        stack.reverse();
        let mut visited = HashSet::new();
        while let Some((trait_, args)) = stack.pop() {
            if self.is_empty_marker_trait(trait_) {
                continue;
            }
            if !self.is_witness_trait(trait_) {
                result.push((trait_, args));
                continue;
            }
            if !visited.insert(trait_) {
                continue;
            }
            let mut supers = (self.super_trait_goals(&WitnessGoal::new(trait_, args)).into_iter())
                .map(|g| (g.trait_, g.args))
                .collect::<Vec<_>>();
            supers.reverse();
            stack.extend(supers);
        }
        result
    }

    /// The goals that get witness type parameters: those of the goals and of their supertraits
    /// (without the traits that are not witnessed, and without duplicates) that are not implied by
    /// another one. The witness of a goal proves the goals of its supertraits too (`witness_closure`):
    /// `T: de::Error` is one parameter `W_T_Error : t_Error<T>, core.t_Error<T>, t_Debug<T>,
    /// t_Display<T>`, and the witness of a concrete type is a bundle (`w_Error<T, ..>`, see
    /// `witness_cs`).
    pub fn elaborate_witness_goals(
        &self,
        goals: impl IntoIterator<Item = WitnessGoal<'db>>,
    ) -> Vec<WitnessGoal<'db>> {
        let all = self.elaborate_all_witness_goals(goals);
        let implied = (all.iter())
            .flat_map(|goal| self.witness_closure(goal))
            .map(|goal| self.witness_key(&goal))
            .collect::<HashSet<_>>();
        (all.into_iter()).filter(|goal| !implied.contains(&self.witness_key(goal))).collect()
    }

    /// The goals of the witness traits among the supertraits of the goal, transitively, without
    /// duplicates: those that its witness proves too.
    pub fn witness_closure(&self, goal: &WitnessGoal<'db>) -> Vec<WitnessGoal<'db>> {
        let key = self.witness_key(goal);
        (self.elaborate_all_witness_goals([goal.clone()]).into_iter())
            .filter(|g| self.witness_key(g) != key)
            .collect()
    }

    /// The goals with their supertraits, without the goals of traits that are not witnessed and
    /// without duplicates.
    fn elaborate_all_witness_goals(
        &self,
        goals: impl IntoIterator<Item = WitnessGoal<'db>>,
    ) -> Vec<WitnessGoal<'db>> {
        let mut result = vec![];
        let mut seen = HashSet::new();
        let goals = goals.into_iter().collect::<Vec<_>>();
        // the goals implied by the supertraits of another goal are elaborated from it: rust-analyzer
        // gives the bounds of associated types (`D::Error: de::Error`) with their supertraits, in
        // an order that differs between crates
        let implied = (goals.iter())
            .flat_map(|goal| self.all_super_trait_goals(goal))
            .map(|goal| self.witness_key(&goal))
            .collect::<HashSet<_>>();
        let mut stack = (goals.into_iter())
            .filter(|goal| !implied.contains(&self.witness_key(goal)))
            .collect::<Vec<_>>();
        stack.reverse();
        let mut visited_traits = HashSet::new();
        while let Some(goal) = stack.pop() {
            let name = self.witness_key(&goal);
            if !visited_traits.insert((goal.trait_, name.clone())) {
                continue;
            }
            // an alias of a supertrait is passed as the witness of that one
            if self.is_witness_trait(goal.trait_) && !self.is_alias_trait(goal.trait_) && seen.insert(name) {
                result.push(goal.clone());
            }
            let mut supers = self.super_trait_goals(&goal);
            supers.reverse();
            stack.extend(supers);
        }
        result
    }

    /// Whether the trait is only another name of its one witness supertrait
    /// (`DeserializeOwned: for<'de> Deserialize<'de>`): it has no items and no type parameters, so
    /// its bounds are passed as the witness of the supertrait. Not those of std, whose bounds the
    /// hand-written code declares (`Eq`).
    fn is_alias_trait(&self, trait_: hir::Trait) -> bool {
        let db = self.db;
        if matches!(self.crate_cs_name(trait_.krate(db)).as_str(), "crt_Core" | "crt_Alloc" | "crt_Std")
            || !trait_.items(db).is_empty()
            || generic_types(&hir::GenericDef::from(trait_).params0(db)).count() != 1
        {
            return false;
        }
        let Some(self_param) = generic_types(&hir::GenericDef::from(trait_).params0(db)).next() else {
            return false;
        };
        let mut supers = (self_param.trait_bounds_with_args(db).into_iter())
            .filter(|&(t, _)| t != trait_ && !ignored_trait(t, db));
        matches!((supers.next(), supers.next()), (Some((t, _)), None) if self.is_witness_trait(t))
    }

    /// The supertraits of the goal, transitively.
    fn all_super_trait_goals(&self, goal: &WitnessGoal<'db>) -> Vec<WitnessGoal<'db>> {
        let mut result = vec![];
        let mut stack = self.super_trait_goals(goal);
        while let Some(goal) = stack.pop() {
            stack.extend(self.super_trait_goals(&goal));
            result.push(goal);
        }
        result
    }

    /// The supertraits of the goal, with the arguments of the goal.
    pub fn super_trait_goals(&self, goal: &WitnessGoal<'db>) -> Vec<WitnessGoal<'db>> {
        let db = self.db;
        let trait_ = goal.trait_;
        let Some(self_param) = generic_types(&hir::GenericDef::from(trait_).params0(db)).next()
        else {
            return vec![];
        };
        (self_param.trait_bounds_with_args(db).into_iter())
            .filter(|&(super_trait, _)| super_trait != trait_)
            .map(|(super_trait, args)| {
                WitnessGoal::new(super_trait, args).instantiate(db, &goal.args)
            })
            .collect()
    }

    /// The name of the witness type parameter for the goal, e.g. `W_T_Clone`, if no other goal of
    /// the declaration has it (see `witness_param_names`).
    fn witness_param_name(&self, goal: &WitnessGoal<'db>) -> String {
        self.witness_param_name_with(goal, goal.trait_.name(self.db).as_str())
    }

    /// What tells the goals apart: the name of the witness type parameter with the qualified name
    /// of the trait (`W_T_SerdeCore_De_Error`).
    pub fn witness_key(&self, goal: &WitnessGoal<'db>) -> String {
        self.witness_param_name_with(goal, &self.trait_qualified_name(goal.trait_))
    }

    fn witness_param_name_with(&self, goal: &WitnessGoal<'db>, trait_name: &str) -> String {
        let mut name = format!("W_{}_{}", self.mangle_type(goal.self_ty()), trait_name);
        // the goal has the types of the type parameters only
        let mut types = goal.args.iter().cloned();
        let args = (hir::GenericDef::from(goal.trait_).params0(self.db).iter())
            .map(|param| matches!(param, hir::GenericParam::TypeParam(_)).then(|| types.next()).flatten())
            .collect::<Vec<_>>();
        for arg in self.named_trait_args(goal.trait_, &args) {
            name.push('_');
            name.push_str(&self.mangle_type(&arg));
        }
        name
    }

    /// The type arguments of a trait (`args[0]` is `Self`) that the names of witnesses have: an
    /// argument of the default `Self` (`Rhs` of `PartialEq`) is omitted.
    /// `args` are those of the generic parameters of the trait, `None` for those without a type
    /// (lifetimes and consts).
    fn named_trait_args(&self, trait_: hir::Trait, args: &[Option<hir::Type<'db>>]) -> Vec<hir::Type<'db>> {
        let db = self.db;
        let params = hir::GenericDef::from(trait_).params0(db);
        let defaults_to_self = |param: &hir::GenericParam| {
            let hir::GenericParam::TypeParam(param) = param else { return false };
            (param.default(db)).is_some_and(|d| d.as_type_param(db).is_some_and(|p| p.is_self(db)))
        };
        let self_name = args[0].as_ref().map(|x| self.mangle_type(x));
        (params.iter().zip(args).skip(1))
            .filter_map(|(param, arg)| Some((param, arg.as_ref()?)))
            .filter(|(param, arg)| {
                // compared by the names: `PartialOrd<Vec<T, A2>> for Vec<T, A1>` has `Self` in C#
                !(defaults_to_self(param) && Some(self.mangle_type(arg)) == self_name)
            })
            .map(|(_, arg)| arg.clone())
            .collect()
    }

    /// The names of the witness type parameters of a declaration with the goals: `W_T_Clone`, with
    /// a number if goals of different traits of the same name would have the same name
    /// (`W_T_Error_1` and `W_T_Error_2` for `T: de::Error + ser::Error`).
    pub fn witness_param_names<'a>(
        &self,
        goals: impl IntoIterator<Item = &'a WitnessGoal<'db>>,
    ) -> Vec<String>
    where
        'db: 'a,
    {
        let goals = goals.into_iter().collect::<Vec<_>>();
        // a delegate is a value: `readT` (see `delegate`)
        let names = (goals.iter())
            .map(|g| match self.is_delegate_trait(g.trait_) {
                true => format!("read{}", self.mangle_type(g.self_ty())),
                false => self.witness_param_name(g),
            })
            .collect::<Vec<_>>();
        let keys = goals.iter().map(|g| self.witness_key(g)).collect::<Vec<_>>();
        (names.iter().enumerate())
            .map(|(i, name)| {
                let mut same_name_keys = vec![];
                for (other_name, key) in names.iter().zip(&keys) {
                    if other_name == name && !same_name_keys.contains(&key) {
                        same_name_keys.push(key);
                    }
                }
                if same_name_keys.len() <= 1 {
                    name.clone()
                } else {
                    let index = same_name_keys.iter().position(|k| *k == &keys[i]).unwrap();
                    format!("{name}_{}", index + 1)
                }
            })
            .collect()
    }

    /// The trait with the path of its module, e.g. `Core_Clone_Clone` for `core::clone::Clone`
    /// (`crt_Core.mod_Clone`).
    pub fn trait_qualified_name(&self, trait_: hir::Trait) -> String {
        let module = self.module_class_cs(trait_.module(self.db));
        let mut parts = (module.split('.'))
            .map(|part| part.strip_prefix("crt_").or_else(|| part.strip_prefix("mod_")).unwrap_or(part))
            .collect::<Vec<_>>();
        let name = trait_.name(self.db);
        parts.push(name.as_str());
        parts.join("_")
    }

    /// The name of the witness struct of a trait impl, e.g. `Impl_Core_Convert_From_Ref_str_for_String`.
    pub fn impl_witness_name(&self, impl_: hir::Impl) -> String {
        let db = self.db;
        let trait_ref = impl_.trait_ref(db).expect("trait impl");
        let trait_ = trait_ref.trait_();
        let mut name = format!("Impl_{}", self.trait_qualified_name(trait_));
        let args = trait_ref.generic_types(db).collect::<Vec<_>>();
        for arg in self.named_trait_args(trait_, &args) {
            name.push('_');
            name.push_str(&self.mangle_type(&arg));
        }
        name.push_str("_for_");
        name.push_str(&self.mangle_type(&impl_.self_ty(db)));
        name
    }

    /// A short identifier for a type, for the names of witnesses.
    pub fn mangle_type(&self, ty: &hir::Type<'db>) -> String {
        let db = self.db;
        let join = |head: &str, parts: Vec<String>| {
            std::iter::once(head.to_string()).chain(parts).collect::<Vec<_>>().join("_")
        };
        if ty.is_unit() {
            "Unit".into()
        } else if ty.is_never() {
            "Never".into()
        } else if let Some(builtin) = ty.as_builtin() {
            builtin.name().as_str().to_string()
        } else if let Some((inner, mutability)) = ty.as_reference() {
            let head = if mutability == hir::Mutability::Mut { "RefMut" } else { "Ref" };
            join(head, vec![self.mangle_type(&inner)])
        } else if let Some((inner, _)) = ty.as_raw_ptr() {
            join("Ptr", vec![self.mangle_type(&inner)])
        } else if let Some(inner) = ty.as_slice() {
            join("Slice", vec![self.mangle_type(&inner)])
        } else if let Some((inner, len)) = ty.as_array(db) {
            // the impls for each length (`[T; 0]`, `[T; 1]`, ...) are of the same C# type
            join(&format!("Array_{len}"), vec![self.mangle_type(&inner)])
        } else if let Some(inner) = ty.as_array_unsized(db) {
            join("Array", vec![self.mangle_type(&inner)])
        } else if ty.is_tuple() {
            join("Tuple", ty.tuple_fields(db).iter().map(|x| self.mangle_type(x)).collect())
        } else if let Some((adt, args)) = ty.as_adt_with_args() {
            let params = generic_types(&hir::GenericDef::from(adt).params0(db)).collect::<Vec<_>>();
            // the holes of the arguments are lifetimes and consts (`ArrayInPlaceVisitor<'a, A>`)
            let args = (args.iter().flatten().zip(params))
                .filter(|(_, param)| !param.is_ignored(db))
                .map(|(arg, _)| self.mangle_type(arg))
                .collect();
            join(adt.name(db).as_str(), args)
        } else if let Some(trait_) = ty.as_dyn_trait() {
            join("Dyn", vec![trait_.name(db).as_str().to_string()])
        } else if let Some(param) = ty.as_type_param(db) {
            self.type_param_base_name(param)
        } else if let Some((param, aliases)) = ty.as_assoc_of_type_param(db) {
            let base = self.mangle_type(&param.ty(db));
            join(&base, aliases.iter().map(|(alias, _)| alias.name(db).as_str().to_string()).collect())
        } else if let Some(traits) = ty.as_impl_traits_with_params(db) {
            join(
                "Impl",
                (traits.iter())
                    .filter(|(t, _)| !ignored_trait(*t, db))
                    .map(|(t, _)| t.name(db).as_str().to_string())
                    .collect(),
            )
        } else if ty.is_fn() || ty.is_closure() {
            "Fn".into()
        } else {
            "X".into()
        }
    }

    /// The C# type of the witness that proves the goal where the code is emitted, as a type
    /// argument: it proves the goals of the supertraits too (`witness_closure`). A witness of the
    /// environment does; another one is in a bundle with the witnesses of the supertraits
    /// (`w_Trait<.., W_Trait, W_Super..>`).
    pub fn witness_cs(&self, goal: &WitnessGoal<'db>) -> String {
        let goal = self.map_witness_goal(goal);
        let (witness, from_env) = self.witness_base_cs(&goal);
        let closure = self.witness_closure(&goal);
        if from_env
            || closure.is_empty()
            || witness.starts_with("r2cs_unsupported")
            // proves the supertraits by itself
            || witness.starts_with(COMPARABLE_WITNESS)
            || witness.starts_with(COMPARABLE_ORD_WITNESS)
            || witness.starts_with(TO_STRING_WITNESS)
        {
            return witness;
        }
        let witnesses = std::iter::once(witness)
            .chain(closure.iter().map(|super_goal| self.witness_base_cs(super_goal).0));
        let iface = self.witness_interface_cs(&goal);
        let (path, args) = match iface.split_once('<') {
            Some((path, args)) => (path.to_string(), Some(args.strip_suffix('>').unwrap().to_string())),
            None => (iface.clone(), None),
        };
        let (module, _) = path.rsplit_once('.').unwrap();
        let bundle = format!("{module}.{}", Self::bundle_name(goal.trait_, self.db));
        super::generic_args(bundle, args.into_iter().chain(witnesses))
    }

    /// The name of the bundle struct of a witness trait with supertraits (`w_Error` of `t_Error`).
    pub fn bundle_name(trait_: hir::Trait, db: &dyn hir::db::HirDatabase) -> String {
        format!("w_{}", &super::names::trait_name(trait_.name(db).as_str())[2..])
    }

    /// The receiver of a call of the method (its C# name) of the trait of the goal: `default(W)`,
    /// or, for a witness type parameter whose constraints have more than one method of the name
    /// (`fmt` of `Debug` and `Display` for `T: Error`), `t_Trait<..>.Via<W>`, which has the method
    /// with only the constraint of the trait.
    pub fn witness_receiver_cs(&self, goal: &WitnessGoal<'db>, method: &str) -> String {
        let goal = self.map_witness_goal(goal);
        if let Some(class) = self.direct_vec_receiver_cs(&goal) {
            return class;
        }
        let (witness, from_env) = self.witness_base_cs(&goal);
        if self.is_delegate_trait(goal.trait_) {
            return witness;
        }
        if from_env
            && let Some(proven) = (self.witness_env_goals.borrow().iter().rev())
                .find_map(|env| env.get(&witness).cloned())
        {
            let db = self.db;
            let having = (proven.iter())
                .filter(|g| {
                    (g.trait_.items(db).into_iter())
                        .filter_map(|item| item.as_function())
                        .any(|f| self.function_name(f) == method)
                })
                .count();
            if having > 1 {
                return format!("{}.Via<{witness}>", self.witness_interface_cs(&goal));
            }
        }
        format!("default({witness})")
    }

    /// `Deref`, `Default` and `FromIterator` of `Vec` are static methods of the class too (in
    /// the hand-written `Vec.cs`), which are called instead of the witness: they are common, and
    /// a call through the witness is larger.
    fn direct_vec_receiver_cs(&self, goal: &WitnessGoal<'db>) -> Option<String> {
        let self_ty = goal.args.first()?;
        let lang = self.lang_items;
        if self_ty.as_adt() != Some(lang.Vec()?.into()) {
            return None;
        }
        let trait_ = Some(goal.trait_);
        (trait_ == lang.Deref() || trait_ == lang.Default() || trait_ == lang.FromIterator())
            .then(|| self.rust_type_to_cs(self_ty))
    }

    /// The C# type of the witness of the goal by itself, without the bundle of `witness_cs`: to call
    /// the methods of the trait on.
    pub fn witness_call_type_cs(&self, goal: &WitnessGoal<'db>) -> String {
        self.witness_base_cs(&self.map_witness_goal(goal)).0
    }

    /// The goal with the ignored parameters of the impl being emitted as their defaults (see
    /// `ignored_impl_params_as_defaults`).
    fn map_witness_goal(&self, goal: &WitnessGoal<'db>) -> WitnessGoal<'db> {
        let db = self.db;
        // the fixed type parameters (see `fixed`)
        let fixed;
        let goal = if goal.args.iter().any(|arg| self.map_fixed(arg).is_some()) {
            fixed = WitnessGoal::new(
                goal.trait_,
                (goal.args.iter()).map(|arg| self.map_fixed(arg).unwrap_or_else(|| arg.clone())).collect(),
            );
            &fixed
        } else {
            goal
        };
        if goal.args.iter().any(|arg| self.type_map.map_type_recursively(arg, db).is_some_and(|x| x != *arg)) {
            WitnessGoal::new(
                goal.trait_,
                (goal.args.iter()).map(|arg| self.type_map.map_type_recursively(arg, db).unwrap_or_else(|| arg.clone())).collect(),
            )
        } else {
            goal.clone()
        }
    }

    /// The witness of the goal by itself, and whether it is one of the environment.
    fn witness_base_cs(&self, goal: &WitnessGoal<'db>) -> (String, bool) {
        let db = self.db;
        let key = self.witness_key(goal);
        if let Some(name) = (self.witness_env.borrow().iter().rev())
            .find_map(|env| env.iter().find(|(k, _)| *k == key).map(|(_, name)| name.clone()))
        {
            return (name, true);
        }
        // `dyn Trait: Trait` and `dyn Trait: Super` of its supertraits. The traits are compared by
        // their C# names, as the traits of excore are those of the real core in C#.
        let same_trait = |a: hir::Trait, b: hir::Trait| {
            a == b || self.trait_qualified_name(a) == self.trait_qualified_name(b)
        };
        if let Some((trait_, args)) = goal.self_ty().as_dyn_trait_with_args()
            && let Some(implemented) = std::iter::once(trait_)
                .chain(self.dyn_supertraits(trait_))
                .find(|&t| same_trait(t, goal.trait_))
        {
            return (self.dyn_witness_impl_cs(trait_, implemented, args), false);
        }
        if (same_trait(goal.trait_, self.lang_items.Index().expect("Index"))
            || same_trait(goal.trait_, self.lang_items.IndexMut().expect("IndexMut")))
            && self.is_builtin_index_type(goal.self_ty())
        {
            return (
                self.unsupported_witness(
                    goal,
                    "the indexing of slices, arrays, `str`, `Vec` and `String` is built into the \
                     transpiler and has no witness",
                ),
                false,
            );
        }
        // the associated types of concrete types (`<Value as IntoDeserializer>::Deserializer` of
        // the bounds of the associated types) are proven by the impls of the types they are
        let args = (goal.args.iter())
            .map(|arg| arg.resolve_associated_type(db))
            .collect::<Vec<_>>();
        // an associated type that is normalized to a type parameter (`Error` of `<Impossible<Ok,
        // Error> as SerializeSeq>::Error` in `impl<Ok, Error: ser::Error> SerializeSeq for
        // Impossible<Ok, Error>`) is proven by its witness in the environment
        let normalized = WitnessGoal::new(goal.trait_, args.clone());
        if self.witness_key(&normalized) != key {
            let key = self.witness_key(&normalized);
            if let Some(name) = (self.witness_env.borrow().iter().rev())
                .find_map(|env| env.iter().find(|(k, _)| *k == key).map(|(_, name)| name.clone()))
            {
                return (name, true);
            }
        }
        if let Some(witness) = self.comparable_witness_cs(goal.trait_, &args) {
            return (witness, false);
        }
        if let Some(witness) = self.comparable_adt_witness_cs(goal.trait_, &args) {
            return (witness, false);
        }
        if let Some(witness) = self.to_string_witness_cs(goal.trait_, &args) {
            return (witness, false);
        }
        let witness = match select_trait_impl(db, goal.trait_, &args) {
            TraitSelection::Impl { impl_, args } => self.impl_witness_cs(impl_, &args),
            TraitSelection::NoImpl => match self.builtin_witness_cs(goal, &args) {
                Some(witness) => witness,
                None => self.unsupported_witness(goal, "no impl or where clause proves it"),
            },
            TraitSelection::Ambiguous => self.unsupported_witness(goal, "more than one impl"),
        };
        (witness, false)
    }

    /// The one witness of the comparison traits of the types that are `IComparable<T>` in C#
    /// with the order of Rust (integers but the 128 bit ones, and without `int_sizes` the pointer sized ones, `bool` and `char`), and the references
    /// to them, which are the values. Not the floats, which are not `Ord`.
    fn comparable_witness_cs(&self, trait_: hir::Trait, args: &[hir::Type<'db>]) -> Option<String> {
        self.core_cmp_trait_name(trait_)?;
        let values = (args.iter())
            .map(|arg| {
                let mut arg = arg.clone();
                while let Some((inner, _)) = arg.as_reference() {
                    arg = inner;
                }
                arg
            })
            .collect::<Vec<_>>();
        let self_ty = values.first()?;
        let builtin = self_ty.as_builtin()?;
        if !(builtin.is_int() || builtin.is_uint() || builtin.is_bool() || builtin.is_char())
            || matches!(builtin.name().as_str(), "i128" | "u128")
            // `nint` and `nuint` are not `IComparable` in netstandard2.0
            || !self.int_sizes && matches!(builtin.name().as_str(), "isize" | "usize")
            || values.iter().any(|arg| arg != self_ty)
        {
            return None;
        }
        Some(format!("{COMPARABLE_WITNESS}<{}>", self.rust_type_to_cs(self_ty)))
    }

    /// The witness of `Ord` and `PartialOrd` of a type that has its order itself
    /// (`is_comparable_adt`), and of the references to it. `PartialEq` stays the witness of its
    /// impl, to which this one forwards.
    fn comparable_adt_witness_cs(&self, trait_: hir::Trait, args: &[hir::Type<'db>]) -> Option<String> {
        if !matches!(self.core_cmp_trait_name(trait_)?, "Ord" | "PartialOrd") {
            return None;
        }
        let values = (args.iter())
            .map(|arg| {
                let mut arg = arg.clone();
                while let Some((inner, _)) = arg.as_reference() {
                    arg = inner;
                }
                arg
            })
            .collect::<Vec<_>>();
        let self_ty = values.first()?;
        if values.iter().any(|arg| arg != self_ty) || !self.is_comparable_adt(self_ty.as_adt()?) {
            return None;
        }
        let eq = self.lang_items.PartialEq()?;
        let eq = self.witness_cs(&WitnessGoal::new(eq, vec![self_ty.clone(), self_ty.clone()]));
        Some(format!("{COMPARABLE_ORD_WITNESS}<{}, {eq}>", self.rust_type_to_cs(self_ty)))
    }

    /// The witness of `Display` of a type whose class writes itself (`is_to_string_adt`), which
    /// calls its `ToString`.
    fn to_string_witness_cs(&self, trait_: hir::Trait, args: &[hir::Type<'db>]) -> Option<String> {
        if !self.is_core_display_trait(trait_) {
            return None;
        }
        let mut self_ty = args.first()?.clone();
        while let Some((inner, _)) = self_ty.as_reference() {
            self_ty = inner;
        }
        self.is_to_string_adt(self_ty.as_adt()?)
            .then(|| format!("{TO_STRING_WITNESS}<{}>", self.rust_type_to_cs(&self_ty)))
    }

    /// Whether the body of `Display::fmt` is in the class of the type, for its `ToString`, so that
    /// the impl needs no witness struct. The same must be answered when the crate of the type is
    /// transpiled and when it is used: the crates that `exstd` replaces are left out, whose real
    /// ones the users see.
    pub fn is_to_string_adt(&self, adt: hir::Adt) -> bool {
        use super::item_exclusion::{has_attr, r2cs_cs_type, should_emit};
        let db = self.db;
        let krate = adt.module(db).krate(db);
        if matches!(
            self.crate_cs_name(krate).as_str(),
            "crt_Core" | "crt_Alloc" | "crt_Std" | "crt_Indexmap" | "crt_Url" | "crt_Uuid" | "crt_Tokio"
        ) || generic_types(&hir::GenericDef::from(adt).params0(db)).any(|p| !p.is_ignored(db))
            || !should_emit(adt, db)
            || super::is_r2cs_native(adt, db)
            || r2cs_cs_type(adt, db).is_some()
            || super::item_exclusion::is_cs_enum(adt, db)
            || super::exceptions::is_exception_enum(adt, db)
            || has_attr(adt, "r2cs_flat_option", db)
        {
            return false;
        }
        let Some(display) = self.lang_items.Display() else { return false };
        let ty = adt.ty(db);
        let impls = (hir::Impl::all_for_type(db, ty).into_iter())
            .filter(|impl_| impl_.trait_(db) == Some(display))
            .collect::<Vec<_>>();
        let [impl_] = impls[..] else { return false };
        let [hir::AssocItem::Function(fmt)] = impl_.items(db)[..] else { return false };
        should_emit(impl_, db)
            && !super::is_r2cs_native(impl_, db)
            && should_emit(fmt, db)
            && !super::is_r2cs_native(fmt, db)
            && super::item_exclusion::attr_value(fmt, "r2cs_cs", db).is_none()
    }

    /// Whether the class of the type compares itself (`CompareTo` with the body of `cmp`), so that
    /// its impls of `Ord` and `PartialOrd` need no witness structs: a type without type parameters
    /// of a crate other than std's, whose `partial_cmp` is `Some(self.cmp(other))`, and which
    /// overrides none of the default methods of the two traits.
    pub fn is_comparable_adt(&self, adt: hir::Adt) -> bool {
        use super::item_exclusion::{has_attr, r2cs_cs_type, should_emit};
        let db = self.db;
        let krate = adt.module(db).krate(db);
        if krate.origin(db).is_lang()
            || generic_types(&hir::GenericDef::from(adt).params0(db)).any(|p| !p.is_ignored(db))
            || !should_emit(adt, db)
            || super::is_r2cs_native(adt, db)
            || r2cs_cs_type(adt, db).is_some()
            || super::item_exclusion::is_cs_enum(adt, db)
            || has_attr(adt, "r2cs_exception", db)
        {
            return false;
        }
        let ty = adt.ty(db);
        let impls = hir::Impl::all_for_type(db, ty.clone());
        let impl_of = |trait_: Option<hir::Trait>| {
            impls.iter().copied().find(|&impl_| {
                impl_.trait_(db) == trait_
                    && impl_.trait_ref(db).is_some_and(|r| {
                        r.generic_types(db).flatten().all(|arg| arg == ty)
                    })
            })
        };
        let (Some(ord), Some(partial)) = (impl_of(self.lang_items.Ord()), impl_of(self.lang_items.PartialOrd()))
        else {
            return false;
        };
        let only = |impl_: hir::Impl, name: &str| match impl_.items(db)[..] {
            [hir::AssocItem::Function(f)] if f.name(db).as_str() == name => Some(f),
            _ => None,
        };
        if [ord, partial].iter().any(|&i| !should_emit(i, db) || super::is_r2cs_native(i, db)) {
            return false;
        }
        let (Some(cmp), Some(partial_cmp)) = (only(ord, "cmp"), only(partial, "partial_cmp")) else {
            return false;
        };
        if !should_emit(cmp, db) || super::is_r2cs_native(cmp, db) || has_attr(cmp, "r2cs_cs", db) {
            return false;
        }
        if partial.is_builtin_derive() {
            // the derived `partial_cmp` is by the fields, as is the derived `cmp`
            return ord.is_builtin_derive();
        }
        let Some(source) = hir::HasSource::source(partial_cmp, db) else { return false };
        let Some(body) = source.value.body() else { return false };
        let body = body.to_string().split_whitespace().collect::<String>();
        let other = body.strip_prefix("{Some(self.cmp(")
            .or_else(|| body.strip_prefix("{Some(Ord::cmp(self,"));
        other.and_then(|rest| rest.strip_suffix("))}"))
            .is_some_and(|other| !other.is_empty() && other.chars().all(|c| c.is_alphanumeric() || c == '_'))
    }

    /// Whether `a[i]` of the type is built into the transpiler (converted to the hand-written
    /// `.Index(i)`): slices, arrays, `str`, `Vec` and `String`, whose `Index` impls are over the
    /// sealed `SliceIndex` (a closed set of impls). References are looked through.
    pub fn is_builtin_index_type(&self, ty: &hir::Type<'db>) -> bool {
        let mut ty = ty.clone();
        while let Some((inner, _)) = ty.as_reference() {
            ty = inner;
        }
        ty.is_slice()
            || ty.is_array()
            || ty.is_str()
            || ty.as_adt().is_some_and(|adt| self.is_hybrid_array(adt))
            || ty.as_adt().is_some_and(|adt| {
                matches!(
                    self.adt_name_cs(adt).as_str(),
                    "crt_Alloc.mod_Vec.s_Vec" | "crt_Alloc.mod_String.s_String"
                )
            })
    }

    /// The witness of an impl built into the compiler, hand-written in the runtime (`Clone.cs`):
    /// `Clone` of `()`, tuples, closures and fn pointers.
    fn builtin_witness_cs(&self, goal: &WitnessGoal<'db>, args: &[hir::Type<'db>]) -> Option<String> {
        let db = self.db;
        let self_ty = &args[0];
        if Some(goal.trait_) != self.lang_items.Clone() {
            return None;
        }
        let self_cs = self.rust_type_to_cs(self_ty);
        if self_ty.is_unit() || self_ty.is_closure() || self_ty.is_fn() {
            // shared: a closure clones its captures, which C# shares
            return Some(format!("r2CsRuntime.Builtin_Clone_Value<{self_cs}>"));
        }
        if self_ty.is_tuple() {
            let fields = self_ty.tuple_fields(db);
            let mut generics = (fields.iter()).map(|x| self.rust_type_to_cs(x)).collect::<Vec<_>>();
            for field in &fields {
                generics.push(self.witness_cs(&WitnessGoal::new(goal.trait_, vec![field.clone()])));
            }
            return Some(format!(
                "r2CsRuntime.Builtin_Clone_Tuple{}<{}>",
                fields.len(),
                generics.join(", ")
            ));
        }
        None
    }

    /// Why `dyn Trait` of the witness trait cannot be represented by `d_Trait`, if it cannot.
    pub fn dyn_witness_unsupported(&self, trait_: hir::Trait) -> Option<&'static str> {
        let db = self.db;
        if !trait_.dyn_compatibility_violations(db).is_empty() {
            return Some("the trait is not dyn compatible");
        }
        for goal in self.dyn_supertrait_goals(trait_) {
            if goal.args.len() > 1 {
                return Some("supertraits with type parameters of a trait object are not supported yet");
            }
            if let Some(reason) = self.dyn_witness_unsupported(goal.trait_) {
                return Some(reason);
            }
        }
        for item in trait_.items(db) {
            match item {
                hir::AssocItem::Function(f) => {
                    if !f.has_self_param(db) || item.includes_self_sized_bounds(db) {
                        return Some("methods without `self` or with `Self: Sized` are not supported yet");
                    }
                }
                _ => return Some("associated types and consts of a trait object are not supported yet"),
            }
        }
        None
    }

    /// `d_Trait<args>`: the C# type of `dyn Trait<args>` of a witness trait (`args` without
    /// `Self`).
    pub fn dyn_witness_iface_cs(&self, trait_: hir::Trait, args: Vec<hir::Type<'db>>) -> String {
        let mut path = self.module_class_cs(trait_.module(self.db));
        path.push('.');
        path.push_str(&super::names::dyn_trait_name(trait_.name(self.db).as_str()));
        super::generic_args(path, args.iter().map(|x| self.rust_type_to_cs(x)))
    }

    /// The witness traits that are supertraits of the trait (transitively), as goals of `Self`
    /// in the declaration of the trait, in the order of `trait_env_goals`.
    pub fn dyn_supertrait_goals(&self, trait_: hir::Trait) -> Vec<WitnessGoal<'db>> {
        let db = self.db;
        let params = hir::GenericDef::from(trait_).params0(db);
        let identity = WitnessGoal::new(trait_, generic_types(&params).map(|x| x.ty(db)).collect());
        let self_ty = identity.self_ty().clone();
        (self.witness_closure(&identity).into_iter())
            .filter(|goal| *goal.self_ty() == self_ty)
            .collect()
    }

    fn dyn_supertraits(&self, trait_: hir::Trait) -> Vec<hir::Trait> {
        self.dyn_supertrait_goals(trait_).into_iter().map(|goal| goal.trait_).collect()
    }

    /// The name of the witness struct of `dyn Trait: Implemented`, as the name of an impl for it
    /// (`Implemented` is `Trait` or one of its supertraits).
    pub fn dyn_witness_impl_name(&self, trait_: hir::Trait, implemented: hir::Trait) -> String {
        let db = self.db;
        format!("Impl_{}_for_Dyn_{}", implemented.name(db).as_str(), trait_.name(db).as_str())
    }

    /// The C# type of the witness of `dyn Trait<args>: Implemented` (`Implemented` is `Trait` or
    /// one of its supertraits).
    pub fn dyn_witness_impl_cs(
        &self,
        trait_: hir::Trait,
        implemented: hir::Trait,
        args: Vec<hir::Type<'db>>,
    ) -> String {
        let mut path = self.module_class_cs(trait_.module(self.db));
        path.push('.');
        path.push_str(&self.dyn_witness_impl_name(trait_, implemented));
        super::generic_args(path, args.iter().map(|x| self.rust_type_to_cs(x)))
    }

    /// The C# type of the witness of an impl with the given type arguments: its witness struct, in
    /// the bundle `w_Trait` of a trait with `r2cs_split_defaults` (`split_default_methods`).
    pub fn impl_witness_cs(&self, impl_: hir::Impl, args: &[hir::Type<'db>]) -> String {
        let db = self.db;
        if impl_.trait_(db).is_some_and(|t| self.is_delegate_trait(t)) {
            return self.delegate_impl_cs(impl_, args);
        }
        // an impl of `Display` whose body is in the class (`is_to_string_adt`)
        if let Some(trait_) = impl_.trait_(db)
            && let Some(witness) = self.to_string_witness_cs(trait_, &[impl_.self_ty(db)])
        {
            return witness;
        }
        let raw = self.impl_witness_struct_cs(impl_, args);
        let trait_ref = impl_.trait_ref(db).expect("trait impl");
        let trait_ = trait_ref.trait_();
        if !self.is_split_defaults_trait(trait_) {
            return raw;
        }
        let Some(iface_args) = self.split_bundle_iface_args(impl_, args) else {
            return self.unsupported_witness(
                &WitnessGoal::new(trait_, vec![impl_.self_ty(db)]),
                "r2cs_split_defaults of a trait with arguments other than its parameters and associated types",
            );
        };
        let iface = super::generic_args(super::ty::CsPathWithArgsMember::cs_path(trait_, self), &iface_args);
        let iface_args = (!iface_args.is_empty()).then(|| iface_args.join(", "));
        let defaults = self.split_default_methods(trait_);
        let overridden = defaults.iter().copied().filter(|&f| self.impl_overrides(impl_, f)).collect::<Vec<_>>();
        let module = self.module_class_cs(trait_.module(db));
        // the small bundle of an impl with that default method only
        if let [f] = overridden[..]
            && self.split_bundle_methods(trait_).contains(&f)
        {
            let bundle = format!("{module}.{}", self.split_bundle_name(trait_, Some(f)));
            return super::generic_args(bundle, iface_args.into_iter().chain([raw.clone(), raw]));
        }
        let slots = std::iter::once(raw.clone()).chain(defaults.into_iter().map(|f| {
            if overridden.contains(&f) { raw.clone() } else { format!("{iface}.DefaultMethods") }
        }));
        let bundle = format!("{module}.{}", self.split_bundle_name(trait_, None));
        super::generic_args(bundle, iface_args.into_iter().chain(slots))
    }

    /// The name of a bundle of a trait with `r2cs_split_defaults`: `w_Trait` with a slot for each
    /// default method, or, with `only`, `w_Trait__F` with one for `m_F` only (`split_bundle_methods`).
    pub fn split_bundle_name(&self, trait_: hir::Trait, only: Option<hir::Function>) -> String {
        let name = Self::bundle_name(trait_, self.db);
        match only {
            None => name,
            Some(f) => format!("{name}__{}", &self.split_method_iface_name(f)["Method_".len()..]),
        }
    }

    /// The default methods of a trait with `r2cs_split_defaults` with a small bundle
    /// (`r2cs_split_bundles = "visit_map, .."`): `w_Trait__F<.., W_Required, W_F>`, the witness
    /// of an impl that has that default method only, which calls `DefaultMethods` for the others.
    /// Its arguments are shorter than those of `w_Trait` in the metadata, where they are written at
    /// each use, but its methods cost about as much as those of `w_Trait`: it is for the methods
    /// that many impls have alone (`visit_map` of the visitors of serde_derive for structs).
    pub fn split_bundle_methods(&self, trait_: hir::Trait) -> Vec<hir::Function> {
        let db = self.db;
        let Some(names) = super::item_exclusion::attr_value(trait_, "r2cs_split_bundles", db) else {
            return vec![];
        };
        let names = names.split(',').map(str::trim).collect::<Vec<_>>();
        (self.split_default_methods(trait_).into_iter())
            .filter(|f| names.contains(&f.name(db).as_str()))
            .collect()
    }

    /// The C# type arguments of the interface of the trait of the impl with the type arguments of
    /// the impl: its type parameters and associated types, these from the impl (`type Value = ..`).
    /// The trait's associated types of the instantiated self type are not normalized, which drops
    /// the lifetimes (`'de` of `Visitor<'de>`).
    fn split_bundle_iface_args(&self, impl_: hir::Impl, args: &[hir::Type<'db>]) -> Option<Vec<String>> {
        use super::ty::generic_params::CsTypeParamSource;
        let db = self.db;
        let trait_ref = impl_.trait_ref(db)?;
        let trait_ = trait_ref.trait_();
        let trait_types = (trait_ref.generic_types(db).flatten()).map(|ty| ty.instantiate(db, args)).collect::<Vec<_>>();
        let sources = self.generic_params_cs_sources(trait_.into(), &[], &trait_types);
        (sources.iter())
            .map(|source| match source {
                CsTypeParamSource::TypeParam(i) => Some(self.rust_type_to_cs(trait_types.get(*i)?)),
                CsTypeParamSource::AliasOfParam(0, aliases) if aliases.len() == 1 => {
                    let name = aliases[0].alias().name(db);
                    let alias = (impl_.items(db).into_iter())
                        .filter_map(|item| item.as_type_alias())
                        .find(|alias| alias.name(db) == name)?;
                    Some(self.rust_type_to_cs(&alias.ty(db).instantiate(db, args)))
                }
                _ => None,
            })
            .collect()
    }

    /// Whether the default methods of the trait are not in the witness structs of its impls
    /// (`r2cs_split_defaults`): the interface of the trait has the nested interfaces `Required`,
    /// with the methods without a default, and `Method_F` for each default method `m_F`, which
    /// takes the witness `W_Self` of the trait for `Self` as its first type parameter. A witness
    /// struct implements `Required` and the `Method_F` of the methods its impl has.
    /// `DefaultMethods`, in the interface, implements every `Method_F` with `Defaults`. The witness
    /// of an impl is the bundle `w_Trait<.., W_Required, W_F..>` (`impl_witness_cs`), which
    /// implements the interface of the trait with the witness struct, or `DefaultMethods` for the
    /// default methods that the impl does not have. Most impls of serde's `Visitor` have one or
    /// two of its 28 default methods. Not with `r2cs_no_split_defaults`, which `--serde-json` adds
    /// to `Visitor`: the visitors are called directly (see `serde_visit`), and the tree shaking
    /// removes the default methods, which nothing calls.
    pub fn is_split_defaults_trait(&self, trait_: hir::Trait) -> bool {
        let has = |name| super::item_exclusion::has_attr(trait_, name, self.db);
        self.is_witness_trait(trait_) && has("r2cs_split_defaults") && !has("r2cs_no_split_defaults")
    }

    /// The default methods of a trait with `r2cs_split_defaults`, in the order of the type
    /// parameters of its bundle.
    pub fn split_default_methods(&self, trait_: hir::Trait) -> Vec<hir::Function> {
        let db = self.db;
        (trait_.items(db).into_iter())
            .filter_map(|item| item.as_function())
            .filter(|&f| super::item_exclusion::should_emit(f, db) && f.has_body(db))
            .collect()
    }

    /// The name of the interface of a default method of a trait with `r2cs_split_defaults`
    /// (`Method_VisitStr` of `m_VisitStr`).
    pub fn split_method_iface_name(&self, f: hir::Function) -> String {
        let name = self.function_name(f);
        format!("Method_{}", name.strip_prefix("m_").unwrap_or(&name))
    }

    /// Whether the impl has the method of its trait (in C#).
    pub fn impl_overrides(&self, impl_: hir::Impl, f: hir::Function) -> bool {
        let db = self.db;
        (impl_.items(db).into_iter()).filter_map(|item| item.as_function()).any(|g| {
            g.name(db) == f.name(db)
                && super::item_exclusion::should_emit(g, db)
                // dropped, so that the default method rejects a sequence
                && !super::item_exclusion::is_derived_struct_visit_seq(g, db)
        })
    }

    /// The C# type of the witness struct of an impl with the given type arguments.
    pub fn impl_witness_struct_cs(&self, impl_: hir::Impl, args: &[hir::Type<'db>]) -> String {
        let impl_ = super::serde_deserialize_with::canonical_impl(impl_, self.db);
        let mut path = self.module_class_cs(impl_.module(self.db));
        path.push('.');
        path.push_str(&self.impl_witness_name(impl_));
        let sources = self.generic_params_cs_sources(impl_.into(), &[], args);
        // the witnesses of the impl are resolved where the impl is used
        super::generic_args(path, self.map_cs_type_param_source(&sources, args))
    }

    /// The C# interface of the trait of the goal, e.g. `t_From<P_T, uint>`.
    pub fn witness_interface_cs(&self, goal: &WitnessGoal<'db>) -> String {
        self.cs_path_with_args(goal.trait_, goal.args.clone())
    }

    /// The constraint of the witness type parameter `name` of the goal, e.g.
    /// `W_T_Clone : struct, t_Clone<P_T>`.
    pub fn witness_constraint_cs(&self, name: &str, goal: &WitnessGoal<'db>) -> String {
        let ifaces = std::iter::once(goal.clone())
            .chain(self.witness_closure(goal))
            .map(|goal| self.witness_interface_cs(&goal))
            .collect::<Vec<_>>();
        format!("{name} : struct, {}", ifaces.join(", "))
    }

    /// Makes the witness type parameters of the goals visible to `witness_cs` while the guard
    /// lives.
    pub fn witness_env_scope(&self, goals: &[WitnessGoal<'db>]) -> impl Drop + '_ {
        struct Guard<'a, 'db>(&'a CodeGenerator<'db>);
        impl Drop for Guard<'_, '_> {
            fn drop(&mut self) {
                self.0.witness_env.borrow_mut().pop();
                self.0.witness_env_goals.borrow_mut().pop();
            }
        }
        let names = self.witness_param_names(goals);
        // the goals first, then those of their supertraits, which they prove too
        let mut env = (goals.iter())
            .map(|g| self.witness_key(g))
            .zip(names.iter().cloned())
            .collect::<Vec<_>>();
        let mut proven = std::collections::HashMap::new();
        for (goal, name) in goals.iter().zip(&names) {
            let closure = self.witness_closure(goal);
            for super_goal in &closure {
                env.push((self.witness_key(super_goal), name.clone()));
            }
            proven.insert(name.clone(), std::iter::once(goal.clone()).chain(closure).collect::<Vec<_>>());
        }
        self.witness_env.borrow_mut().push(env);
        self.witness_env_goals.borrow_mut().push(proven);
        Guard(self)
    }

    fn unsupported_witness(&self, goal: &WitnessGoal<'db>, reason: &str) -> String {
        let db = self.db;
        let id = "r2cs_unsupported_witness";
        crate::codegen::diagnostics::error(
            id,
            format!(
                "`{}: {}`: {reason}",
                goal.self_ty().debug_display(db),
                goal.trait_.name(db).as_str(),
            ),
            "<unknown>",
        );
        id.to_string()
    }
}

/// The hand-written witness of `to_string_witness_cs` (`Core/Fmt.cs`).
pub const TO_STRING_WITNESS: &str = "r2CsRuntime.ToStringDisplay";

/// The trait of an item in a trait, if any.
#[allow(dead_code)]
/// The hand-written witness of `comparable_witness_cs` (`Core/CmpImpls.cs`).
const COMPARABLE_WITNESS: &str = "r2CsRuntime.ComparableWitness";

/// The hand-written witness of `comparable_adt_witness_cs`.
const COMPARABLE_ORD_WITNESS: &str = "r2CsRuntime.ComparableOrdWitness";

pub fn container_trait(f: hir::Function, db: &dyn hir::db::HirDatabase) -> Option<hir::Trait> {
    match f.container(db) {
        hir::ItemContainer::Trait(t) => Some(t),
        _ => None,
    }
}
