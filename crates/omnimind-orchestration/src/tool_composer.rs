//! ToolComposer graph — port of `src/tools/tool_composer.py`.
//!
//! Scope: static validation, dependency resolution, topological ordering,
//! cycle detection and metadata. **Real tool execution is out of scope**
//! (no tool registry, no I/O side effects); the composer only knows about
//! declared tools and their declared dependencies.
//!
//! Semantics mapped from the Python reference:
//! - missing tool/dependency is an error (Python raises `ValueError`, Rust
//!   returns `ComposerError::MissingDependency`);
//! - Kahn topological order; the reference falls back to the original order
//!   when a cycle is found (and logs a warning) — Rust surfaces the cycle
//!   explicitly instead of silently emitting an invalid order;
//! - the reference's auto-dependency heuristic (`read` before `write`, see
//!   `ToolCategory`) is reproduced as `auto_dependencies` (see PORT_NOTES);
//! - ordering is canonical: when several nodes are ready, the lexicographically
//!   smallest is chosen (the reference used FIFO/insertion order, which is
//!   not stable across input reorderings).

use serde_json::{json, Value};

/// Source module the port was derived from.
pub const SOURCE: &str = "src/tools/tool_composer.py";
/// Metadata schema tag emitted by `ToolGraph::metadata`.
pub const SCHEMA: &str = "omnimind-tool-graph/1";

/// Categories from `src/tools/tool_base.py` (subset relevant to the heuristic).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolCategory {
    Perception,
    Action,
    Orchestration,
    Integration,
    Memory,
    Security,
    Reasoning,
    Personality,
    Feedback,
    Telemetry,
    Workflow,
}

impl ToolCategory {
    /// Category string as used in the Python framework.
    pub fn as_str(self) -> &'static str {
        match self {
            ToolCategory::Perception => "perception",
            ToolCategory::Action => "action",
            ToolCategory::Orchestration => "orchestration",
            ToolCategory::Integration => "integration",
            ToolCategory::Memory => "memory",
            ToolCategory::Security => "security",
            ToolCategory::Reasoning => "reasoning",
            ToolCategory::Personality => "personality",
            ToolCategory::Feedback => "feedback",
            ToolCategory::Telemetry => "telemetry",
            ToolCategory::Workflow => "workflow",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        Some(match s {
            "perception" => ToolCategory::Perception,
            "action" => ToolCategory::Action,
            "orchestration" => ToolCategory::Orchestration,
            "integration" => ToolCategory::Integration,
            "memory" => ToolCategory::Memory,
            "security" => ToolCategory::Security,
            "reasoning" => ToolCategory::Reasoning,
            "personality" => ToolCategory::Personality,
            "feedback" => ToolCategory::Feedback,
            "telemetry" => ToolCategory::Telemetry,
            "workflow" => ToolCategory::Workflow,
            _ => return None,
        })
    }
}

/// A tool node: name, optional category and declared dependencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolNode {
    pub name: String,
    pub category: Option<ToolCategory>,
    pub dependencies: Vec<String>,
}

impl ToolNode {
    pub fn new(name: impl Into<String>, dependencies: Vec<String>) -> Self {
        Self {
            name: name.into(),
            category: None,
            dependencies,
        }
    }

    pub fn with_category(
        mut self,
        category: Option<ToolCategory>,
    ) -> Self {
        self.category = category;
        self
    }

    /// Build from a JSON object: `{"name": ..., "category": "...", "dependencies": [...]}`.
    /// Missing/invalid fields yield descriptive errors; no silent coercion.
    pub fn from_json(value: &Value) -> std::result::Result<Self, ComposerError> {
        let name = value
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| ComposerError::InvalidTool {
                name: "(unknown)".into(),
                reason: "missing or non-string `name`".into(),
            })?
            .trim()
            .to_string();
        if name.is_empty() {
            return Err(ComposerError::InvalidTool {
                name,
                reason: "empty tool name".into(),
            });
        }
        let category = match value.get("category") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => Some(ToolCategory::from_str(s).ok_or_else(
                || ComposerError::InvalidTool {
                    name: name.clone(),
                    reason: format!("unknown category `{s}`"),
                },
            )?),
            Some(_) => {
                return Err(ComposerError::InvalidTool {
                    name,
                    reason: "`category` must be a string".into(),
                })
            }
        };
        let deps = match value.get("dependencies") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    let dep = item.as_str().ok_or_else(|| ComposerError::InvalidTool {
                        name: name.clone(),
                        reason: "dependency must be a string".into(),
                    })?;
                    if dep.trim().is_empty() {
                        return Err(ComposerError::InvalidTool {
                            name: name.clone(),
                            reason: "empty dependency name".into(),
                        });
                    }
                    out.push(dep.to_string());
                }
                out
            }
            Some(_) => {
                return Err(ComposerError::InvalidTool {
                    name,
                    reason: "`dependencies` must be an array (or null)".into(),
                })
            }
        };
        Ok(Self {
            name,
            category,
            dependencies: deps,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposerError {
    /// Duplicate tool name in the input.
    DuplicateTool {
        /// Name that appears more than once.
        name: String,
    },
    /// A dependency was declared for a tool that is not in the registry.
    MissingDependency {
        /// Tool declaring the dependency.
        tool: String,
        /// Unknown dependency name.
        dependency: String,
    },
    /// Cycle in the dependency graph; `members` are the nodes still unresolved.
    Cycle {
        /// Nodes involved in (or downstream of) a cycle, in registry order.
        members: Vec<String>,
    },
    /// Empty or malformed tool definition.
    InvalidTool {
        /// Tool name from the input (or `(unknown)` when missing).
        name: String,
        /// Why the definition was rejected.
        reason: String,
    },
}

impl std::fmt::Display for ComposerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ComposerError::DuplicateTool { name } => {
                write!(f, "duplicate tool definition: `{name}`")
            }
            ComposerError::MissingDependency { tool, dependency } => write!(
                f,
                "tool `{tool}` depends on unknown tool `{dependency}`"
            ),
            ComposerError::Cycle { members } => {
                write!(f, "dependency cycle detected among: {}", members.join(", "))
            }
            ComposerError::InvalidTool { name, reason } => {
                write!(f, "invalid tool `{name}`: {reason}")
            }
        }
    }
}

impl std::error::Error for ComposerError {}

/// Result alias for composer operations.
pub type Result<T> = std::result::Result<T, ComposerError>;

/// Declared tools used for validation/ordering (execution excluded).
pub struct ToolGraph {
    tools: Vec<ToolNode>,
}

impl ToolGraph {
    /// Build a graph from tool nodes, rejecting duplicate names.
    pub fn new(tools: Vec<ToolNode>) -> Result<Self> {
        let mut seen = std::collections::HashSet::new();
        for tool in &tools {
            if !seen.insert(tool.name.clone()) {
                return Err(ComposerError::DuplicateTool {
                    name: tool.name.clone(),
                });
            }
        }
        Ok(Self { tools })
    }

    /// Build from a JSON array of tool objects (name/category/dependencies).
    pub fn from_json(tools: &[Value]) -> Result<Self> {
        let nodes: std::result::Result<Vec<ToolNode>, ComposerError> =
            tools.iter().map(ToolNode::from_json).collect();
        Self::new(nodes?)
    }

    /// Number of declared tools.
    pub fn len(&self) -> usize {
        self.tools.len()
    }

    /// True when no tools are declared.
    pub fn is_empty(&self) -> bool {
        self.tools.is_empty()
    }

    /// Names of declared tools in registry order.
    pub fn tool_names(&self) -> impl Iterator<Item = &str> {
        self.tools.iter().map(|t| t.name.as_str())
    }

    /// Apply the reference heuristic: an `action` tool named after a write
    /// depends on the perception tool that reads what it writes.
    /// (`read` + `write` subset of the Python rule; other categories ignored.)
    pub fn auto_dependencies(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for tool in &self.tools {
            if tool.category != Some(ToolCategory::Action) {
                continue;
            }
            let lower = tool.name.to_lowercase();
            if !lower.contains("write") {
                continue;
            }
            for other in &self.tools {
                if other.name == tool.name {
                    continue;
                }
                if other.category == Some(ToolCategory::Perception)
                    && other.name.to_lowercase().contains("read")
                {
                    out.push((tool.name.clone(), other.name.clone()));
                }
            }
        }
        out
    }

    /// Reference semantics: a dependency must exist in the registry.
    pub fn validate(&self) -> Result<()> {
        let known: std::collections::HashSet<&str> =
            self.tools.iter().map(|t| t.name.as_str()).collect();
        for tool in &self.tools {
            for dep in &tool.dependencies {
                if !known.contains(dep.as_str()) {
                    return Err(ComposerError::MissingDependency {
                        tool: tool.name.clone(),
                        dependency: dep.clone(),
                    });
                }
            }
        }
        Ok(())
    }

    /// Kahn: number of dependencies per node (incoming edges in the
    /// "tool depends on dep" direction). A tool is ready when its count is 0;
    /// emitting it decrements the count of each dependent.
    fn indegree(&self) -> std::collections::HashMap<String, usize> {
        self.tools
            .iter()
            .map(|t| (t.name.clone(), t.dependencies.len()))
            .collect()
    }

    /// Tools that directly depend on `name` (edges `name -> dependent`).
    fn dependents_of(&self, name: &str) -> Vec<String> {
        self.tools
            .iter()
            .filter(|t| t.dependencies.iter().any(|d| d == name))
            .map(|t| t.name.clone())
            .collect()
    }

    /// Kahn topological order with a deterministic ready-set selection
    /// (lexicographically smallest ready node first). Requires `validate()`.
    pub fn topological_order(&self) -> Result<Vec<String>> {
        self.validate()?;
        let mut indegree = self.indegree();
        let mut remaining: Vec<String> = self.tools.iter().map(|t| t.name.clone()).collect();
        let mut order = Vec::with_capacity(remaining.len());

        while !remaining.is_empty() {
            let pos = remaining
                .iter()
                .enumerate()
                .filter(|(_, n)| indegree[n.as_str()] == 0)
                .min_by(|(_, a), (_, b)| a.cmp(b))
                .map(|(i, _)| i)
                .ok_or_else(|| ComposerError::Cycle {
                    members: remaining.clone(),
                })?;
            let node = remaining.remove(pos);
            order.push(node.clone());
            for dependent in self.dependents_of(&node) {
                let d = indegree[dependent.as_str()] - 1;
                indegree.insert(dependent, d);
            }
        }
        Ok(order)
    }

    /// Diagnostics: ok with the topological order, or the error message.
    fn diagnostics(&self) -> Value {
        match self.validate() {
            Ok(()) => match self.topological_order() {
                Ok(order) => json!({ "status": "ok", "order": order }),
                Err(e) => json!({ "status": "error", "error": e.to_string() }),
            },
            Err(e) => json!({ "status": "error", "error": e.to_string() }),
        }
    }

    /// Metadata for consumers: declared tools, dependency counts, the
    /// topological order (or the cycle), and diagnostics.
    pub fn metadata(&self) -> Value {
        let diagnostics = self.diagnostics();
        let tools: Vec<Value> = self
            .tools
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "category": t.category.map(|c| c.as_str()),
                    "dependency_count": t.dependencies.len(),
                    "dependencies": t.dependencies,
                })
            })
            .collect();
        json!({
            "schema": SCHEMA,
            "source": SOURCE,
            "tool_count": self.len(),
            "total_dependencies": self.tools.iter().map(|t| t.dependencies.len()).sum::<usize>(),
            "tools": tools,
            "diagnostics": diagnostics,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn graph(tools: Vec<ToolNode>) -> ToolGraph {
        ToolGraph::new(tools).expect("valid graph")
    }

    fn names(tools: &[(&str, Vec<&str>)]) -> Vec<ToolNode> {
        tools
            .iter()
            .map(|(n, d)| ToolNode::new(*n, d.iter().map(|s| s.to_string()).collect()))
            .collect()
    }

    #[test]
    fn valid_pipeline_ordering() {
        let g = graph(names(&[
            ("logger", vec![]),
            ("fetch", vec!["logger"]),
            ("parse", vec!["fetch"]),
            ("store", vec!["parse", "logger"]),
        ]));
        assert_eq!(
            g.topological_order().unwrap(),
            vec!["logger", "fetch", "parse", "store"]
        );
        assert!(g.validate().is_ok());
        assert_eq!(g.len(), 4);
        assert_eq!(g.tool_names().collect::<Vec<_>>(), vec!["logger", "fetch", "parse", "store"]);
    }

    #[test]
    fn missing_dependency() {
        let g = graph(names(&[("fetch", vec!["nonexistent"])]));
        assert_eq!(
            g.validate().unwrap_err(),
            ComposerError::MissingDependency {
                tool: "fetch".into(),
                dependency: "nonexistent".into(),
            }
        );
        assert!(g.topological_order().is_err());
        assert!(g.metadata()["diagnostics"]["status"] == "error");
    }

    #[test]
    fn cycle_detected() {
        let g = graph(names(&[
            ("a", vec!["c"]),
            ("b", vec!["a"]),
            ("c", vec!["b"]),
            ("logger", vec![]),
        ]));
        let err = g.topological_order().unwrap_err();
        assert!(matches!(err, ComposerError::Cycle { .. }), "got {err:?}");
        assert!(err.to_string().contains("cycle"));
        assert!(g.metadata()["diagnostics"]["status"] == "error");
    }

    #[test]
    fn ordering_is_stable_under_registry_reordering() {
        let base = names(&[
            ("a", vec![]),
            ("b", vec!["a"]),
            ("c", vec![]),
            ("d", vec!["c", "b"]),
        ]);
        let forward = graph(base.clone()).topological_order().unwrap();
        let mut reversed = base.clone();
        reversed.reverse();
        let backward = graph(reversed).topological_order().unwrap();
        assert_eq!(forward, backward);
        assert_eq!(forward, vec!["a", "b", "c", "d"]);

        // Deterministic tie-break: ready set {a,c} -> a first.
        let tie = graph(names(&[
            ("z", vec![]),
            ("a", vec![]),
            ("m", vec!["a", "z"]),
        ]));
        assert_eq!(tie.topological_order().unwrap(), vec!["a", "z", "m"]);
    }

    #[test]
    fn empty_and_duplicate_inputs() {
        let g = graph(vec![]);
        assert!(g.is_empty());
        assert_eq!(g.topological_order().unwrap(), Vec::<String>::new());

        let dup = ToolGraph::new(names(&[("x", vec![]), ("x", vec![])]));
        assert!(matches!(dup, Err(ComposerError::DuplicateTool { .. })));
    }

    #[test]
    fn json_parsing_and_metadata() {
        let g = ToolGraph::from_json(&[
            json!({"name": "fetch", "dependencies": ["logger"]}),
            json!({"name": "logger"}),
            json!({"name": "parse", "dependencies": null}),
        ])
        .unwrap();
        assert_eq!(
            g.topological_order().unwrap(),
            vec!["logger", "fetch", "parse"]
        );
        let meta = g.metadata();
        assert_eq!(meta["schema"], "omnimind-tool-graph/1");
        assert_eq!(meta["tool_count"], 3);
        assert_eq!(meta["total_dependencies"], 1);
        assert_eq!(meta["diagnostics"]["status"], "ok");
        assert!(ToolNode::from_json(&json!({"name": ""})).is_err());
        assert!(ToolNode::from_json(&json!({"dependencies": []})).is_err());
        assert!(ToolGraph::from_json(&[json!({"name": "a", "dependencies": "x"})]).is_err());
        assert!(ToolNode::from_json(&json!({"name": "a", "category": "bogus"})).is_err());
        assert_eq!(
            ToolNode::from_json(&json!({"name": "a", "category": "action"}))
                .unwrap()
                .category,
            Some(ToolCategory::Action)
        );
    }

    #[test]
    fn auto_dependencies_reproduce_heuristic() {
        // from_json path sets the category; here we set it explicitly.
        let mut read = ToolNode::new("read_file", Vec::new());
        read.category = Some(ToolCategory::Perception);
        let mut write = ToolNode::new("write_file", Vec::new());
        write.category = Some(ToolCategory::Action);
        let g = ToolGraph::new(vec![read, write]).unwrap();
        assert_eq!(g.auto_dependencies(), vec![("write_file".to_string(), "read_file".to_string())]);
        // Adding it keeps the order canonical.
        let mut nodes = g.tools_for_test();
        nodes[1].dependencies = g.auto_dependencies()
            .into_iter()
            .filter(|(t, _)| t == "write_file")
            .map(|(_, d)| d)
            .collect();
        let g2 = ToolGraph::new(nodes).unwrap();
        assert_eq!(g2.topological_order().unwrap(), vec!["read_file", "write_file"]);
    }

    // Test helper: expose the private slice for the heuristic test above.
    impl ToolGraph {
        fn tools_for_test(&self) -> Vec<ToolNode> {
            self.tools.clone()
        }
    }
}