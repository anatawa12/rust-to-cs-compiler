pub mod eir;
mod emitter;
mod semantics;
mod transformer;

pub use emitter::EirEmitter;
pub use emitter::EirStatic;
pub use emitter::ItemInBody;
pub use semantics::{Binding, EirSemantics, SyntheticInfo, SyntheticResolution};
