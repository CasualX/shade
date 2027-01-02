//! Immediate-mode drawing module.

use cvmath::*;
use super::*;

mod drawbuf;
mod pool;

pub use self::drawbuf::{DrawCommand, DrawBuffer, DrawBuilder, PipelineState, PrimBuilder};
pub use self::pool::DrawPool;

/// Independent primitives that [DrawBuilder] can batch together.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum PrimType {
	/// Three indices per triangle.
	Triangles,
	/// Two indices per line.
	Lines,
}
