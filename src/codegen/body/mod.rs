pub mod eir;
mod emitter;
mod immutable_moves;
mod semantics;
mod transformer;

pub(crate) use emitter::escape_cs;
pub use emitter::EirEmitter;
pub use emitter::EirStatic;
pub use emitter::ItemInBody;
pub use semantics::{Binding, EirSemantics, SyntheticInfo, SyntheticResolution};
