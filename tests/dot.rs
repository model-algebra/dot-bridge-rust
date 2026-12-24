use std::io::Write;
use std::process::{Command, Stdio};

use dot_bridge::*;
use model_algebra_common::{Model, ModelBridge, ModelSet, ModelSetBridge};
use serde_json::{Value, json};

fn read(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn set(json: &[Value]) -> ModelSet {
    ModelSet::from_json(json).unwrap()
}

fn shop() -> Vec<Value> {
    ["user", "delivery_type", "discount", "product", "order"]
        .iter()
        .map(|n| read(&format!("shop_database/{n}.json")))
        .collect()
}

fn events() -> Vec<Value> {
    read("events.json").as_array().unwrap().clone()
}

fn golden(name: &str) -> String {
    read("golden.json")[name].as_str().unwrap().to_string()
}

fn has_dot() -> bool {
    Command::new("dot").arg("-V").output().is_ok()
}

/// Renders with Graphviz; fails on warnings.
fn render(dot: &str, format: &str) -> String {
    let mut child = Command::new("dot")
        .arg(format!("-T{format}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(dot.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stderr.trim().is_empty(),
        "dot: {stderr}"
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn output_is_the_one_of_the_typescript_bridge() {
    let options = |o: DotBridgeOptions| DotSetBridge::new(o);
    let cases: Vec<(&str, String)> = vec![
        ("shop", DotSetBridge::default().to_target(&set(&shop())).unwrap()),
        ("events", DotSetBridge::default().to_target(&set(&events())).unwrap()),
        ("events_tb", options(DotBridgeOptions { rankdir: RankDir::TB, ..Default::default() }).to_target(&set(&events())).unwrap()),
        ("events_colored", options(DotBridgeOptions { colored_edges: true, ..Default::default() }).to_target(&set(&events())).unwrap()),
        ("shop_colored", options(DotBridgeOptions { colored_edges: true, ..Default::default() }).to_target(&set(&shop())).unwrap()),
        ("shop_options", options(DotBridgeOptions {
            graph_name: Some("shop".into()), fontname: "Arial".into(), types: false,
            graph_attributes: attributes([("ranksep", 2.into()), ("splines", "ortho".into())]),
            node_attributes: attributes([("fontsize", 12.into())]),
            edge_attributes: attributes([("color", "gray".into())]),
            ..Default::default()
        }).to_target(&set(&shop())).unwrap()),
        ("order", DotBridge::default().to_target(&Model::from_json(&shop()[4]).unwrap()).unwrap()),
        ("odd", DotSetBridge::default().to_target(&set(&[json!({ "metadata": { "name": "Odd {name}", "version": "1" }, "fields": [{ "name": "a|b <c> \"d\" \\e", "type": "TEXT" }] })])).unwrap()),
    ];
    let examples = [
        "all_types_model.json",
        "person_search_model.json",
        "user_core_model.json",
        "user_db_model.json",
        "user_extended_model.json",
        "user_core_add_extended.json",
    ];
    let examples: Vec<(&str, String)> = examples
        .iter()
        .map(|n| {
            (
                *n,
                DotBridge::default()
                    .to_target(&Model::from_json(&read(n)).unwrap())
                    .unwrap(),
            )
        })
        .collect();
    for (name, dot) in cases.iter().chain(examples.iter()) {
        assert_eq!(*dot, golden(name), "{name}");
        if has_dot() {
            render(dot, "plain");
        }
    }
}

#[test]
fn graphviz_shows_escaped_text_as_it_is() {
    if !has_dot() {
        return;
    }
    let svg = render(&golden("odd"), "svg");
    assert!(svg.contains(">Odd {name}</text>"));
    assert!(svg.contains(">a|b &lt;c&gt; &quot;d&quot; \\e : TEXT</text>"));
}

#[test]
fn rows_and_edges() {
    let dot = DotSetBridge::default().to_target(&set(&events())).unwrap();
    assert!(dot.contains(r#""Venue":"parentId" -> "Venue":"id" [label="on delete set null"];"#));
    assert!(dot.contains(r#""Venue":"tags" -> "Tag" [style="dashed", arrowhead="crow"];"#));
    assert!(dot.contains("\t\"Tag\" [shape=\"box\", style=\"dashed\"];"));
    assert!(dot.contains(r"<f2> price\ range\ :\ DECIMAL(8,2)\l"));
    assert!(!dot.contains("color="));
    assert!(
        DotSetBridge::default()
            .to_model(&"digraph {}".to_string())
            .unwrap_err()
            .to_string()
            .contains("not supported")
    );
    assert!(
        DotBridge::default()
            .to_model(&"digraph {}".to_string())
            .unwrap_err()
            .to_string()
            .contains("not supported")
    );
}

#[test]
fn type_texts() {
    let p = |v: Value| v.as_object().cloned();
    assert_eq!(type_text("STRING", None), "STRING");
    assert_eq!(
        type_text("STRING", p(json!({ "length": 20 })).as_ref()),
        "STRING(20)"
    );
    assert_eq!(
        type_text("DECIMAL", p(json!({ "precision": 12 })).as_ref()),
        "DECIMAL(12)"
    );
    assert_eq!(
        type_text("TIMESTAMP_TZ", p(json!({ "precision": 3 })).as_ref()),
        "TIMESTAMP_TZ(3)"
    );
    assert_eq!(
        type_text(
            "ARRAY",
            p(json!({ "items": { "type": "STRING", "parameters": { "length": 5 } } })).as_ref()
        ),
        "ARRAY(STRING(5))"
    );
    assert_eq!(
        type_text("RANGE", p(json!({ "items": { "type": "DATE" } })).as_ref()),
        "RANGE(DATE)"
    );
    assert_eq!(
        type_text("ENUM", p(json!({ "values": ["A"] })).as_ref()),
        "ENUM"
    );
}

#[test]
fn escaping() {
    assert_eq!(
        record_text("a {b} | <c> \"d\" \\e\nf"),
        r#"a\ \{b\}\ \|\ \<c\>\ \"d\"\ \\e\ f"#
    );
    assert_eq!(quote_id("a \"b\" \\c\nd"), r#""a \"b\" \\c\nd""#);
}

#[test]
fn colors() {
    assert_eq!(hsl_to_hex(0.0, 1.0, 0.5), "#ff0000");
    assert_eq!(hsl_to_hex(1.0 / 3.0, 1.0, 0.5), "#00ff00");
    assert_eq!(hsl_to_hex(2.0 / 3.0, 1.0, 0.5), "#0000ff");
    assert_eq!(hsl_to_hex(0.0, 0.0, 1.0), "#ffffff");
    assert_eq!(hsl_to_hex(0.5, 0.85, 0.4), "#0fbdbd");
    let names: Vec<String> = (0..6).map(|i| format!("M{i}")).collect();
    let edges: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "T")).collect();
    let colors = edge_colors(&edges);
    let mut sorted = colors.clone();
    sorted.sort();
    let mut hues: Vec<String> = (0..6)
        .map(|i| hsl_to_hex(i as f64 / 6.0, 0.85, 0.4))
        .collect();
    hues.sort();
    assert_eq!(sorted, hues);
    let reversed: Vec<(&str, &str)> = edges.iter().rev().cloned().collect();
    assert_eq!(
        edge_colors(&reversed),
        colors.iter().rev().cloned().collect::<Vec<_>>()
    );
    assert!(edge_colors(&[]).is_empty());
    assert_eq!(
        edge_colors(&[("A", "B"), ("A", "B")]),
        [hsl_to_hex(0.0, 0.85, 0.4), hsl_to_hex(0.5, 0.85, 0.4)]
    );
}
