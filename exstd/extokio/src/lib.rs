#![cfg_attr(r2cs, r2cs_name_override = "crt_Tokio")]
// The part of tokio that vrc-get-vpm's io::tokio uses, on System.IO.
// The modules are the definition paths of the real tokio, so that the C# names match.
// The operations are the blocking ones of exstd's std::fs, run on the thread pool like tokio does.

pub mod fs;
pub mod io;
