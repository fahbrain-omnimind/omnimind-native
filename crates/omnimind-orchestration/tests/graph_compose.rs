//! Integration tests: JSON -> graph -> order -> metadata, and error shapes.

use omnimind_orchestration::tool_composer::{ComposerError, ToolGraph, ToolNode};
use serde_json::json;

#[test]
fn compose_from_json_config() {
    let tools = vec![
        json!({"name": "ingest", "dependencies": []}),
        json!({"name": "enrich", "dependencies": ["ingest"]}),
        json!({"name": "persist", "dependencies": ["enrich"]}),
        json!({"name": "notify", "dependencies": ["persist"]}),
    ];
    let g = ToolGraph::from_json(&tools).unwrap();
    assert_eq!(
        g.topological_order().unwrap(),
        vec!["ingest", "enrich", "persist", "notify"]
    );
    assert_eq!(g.len(), 4);
    assert_eq!(g.tool_names().count(), 4);
}

#[test]
fn error_variants_display() {
    let missing = ToolGraph::new(vec![ToolNode::new("a", vec!["ghost".to_string()])])
    .unwrap();
    assert!(matches!(
        missing.validate().unwrap_err(),
        ComposerError::MissingDependency { .. }
    ));
    let cycle = ToolGraph::new(vec![
        ToolNode::new("a", vec!["b".to_string()]),
        ToolNode::new("b", vec!["a".to_string()]),
    ])
    .unwrap();
    match cycle.topological_order().unwrap_err() {
        ComposerError::Cycle { members } => assert_eq!(members, vec!["a", "b"]),
        other => panic!("unexpected: {other}"),
    }
    assert!(format!("{}", ComposerError::Cycle { members: vec!["x".into()] }).contains("x"));
}