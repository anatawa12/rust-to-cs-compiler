// `a[i]` of slices, arrays, `str`, `Vec` and `String` (the impls over `SliceIndex`) is built into
// the transpiler: it is converted to the hand-written `.Index(i)`, so they have no impls here.
pub mod index {
    pub trait Index<Idx: ?Sized> {
        type Output: ?Sized;

        fn index(&self, index: Idx) -> &Self::Output;
    }

    // TODO: `IndexMut<Idx>: Index<Idx>` returns `Self::Output` of the supertrait, which the
    //  witness interface cannot name yet (the interface of a trait takes the associated types of
    //  its own only)
}

// ex crates implement the real `Deref`, which autoderef uses: this one defines its C# interface
pub mod deref {
    pub trait Deref {
        type Target: ?Sized;

        fn deref(&self) -> &Self::Target;
    }

    // TODO: `DerefMut: Deref` returns `Self::Target` of the supertrait, which the witness
    //  interface of a trait cannot name yet (see `IndexMut`). Mutable derefs use `Deref`.
}
