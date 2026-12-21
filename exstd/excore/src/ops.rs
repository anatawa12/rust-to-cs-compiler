// `a[i]` of slices, arrays, `str`, `Vec` and `String` (the impls over `SliceIndex`) is built into
// the transpiler: it is converted to the hand-written `.Index(i)`, so they have no impls here.
pub mod index {
    pub trait Index<Idx: ?Sized> {
        type Output: ?Sized;

        fn index(&self, index: Idx) -> &Self::Output;
    }

    pub trait IndexMut<Idx: ?Sized>: Index<Idx> {
        fn index_mut(&mut self, index: Idx) -> &mut Self::Output;
    }
}

// ex crates implement the real `Deref`, which autoderef uses: this one defines its C# interface
pub mod deref {
    pub trait Deref {
        type Target: ?Sized;

        fn deref(&self) -> &Self::Target;
    }

    pub trait DerefMut: Deref {
        fn deref_mut(&mut self) -> &mut Self::Target;
    }
}
