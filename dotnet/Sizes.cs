#if R2CS_INT_SIZES
global using usize = System.Int32;
global using isize = System.Int32;
#else
global using usize = nuint;
global using isize = nint;
#endif
