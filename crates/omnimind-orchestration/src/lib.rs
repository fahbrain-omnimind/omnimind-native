//! ToolComposer graph — port of `src/tools/tool_composer.py`.
//!
//! Scope: static validation, dependency resolution, topological ordering,
//! cycle detection and metadata. **Real tool execution is out of scope**
//! (no tool registry, no I/O side effects); the composer only knows about
//! declared tools and their declared dependencies.
//!
//! Ordering (Kahn, lexicographic tie-break on the ready set) is canonical:
//! two registries containing the same tools and dependencies produce the same
//! order regardless of insertion order.

pub mod tool_composer;

/// Source module the port was derived from.
/// Source module the port was derived from.
pub const SOURCE: &str = "src/tools/tool_composer.py";
/// Metadata schema tag emitted by `ToolGraph::metadata`.
pub const SCHEMA: &str = "omnimind-tool-graph/1";