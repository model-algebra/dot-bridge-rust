//! Pieces of the DOT language (<https://graphviz.org/doc/info/lang.html>) and of record labels
//! (<https://graphviz.org/doc/info/shapes.html#record>).

use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;

/// Value of a DOT attribute: strings are quoted and escaped, escaped strings only quoted, numbers and booleans
/// written as they are.
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeValue {
    Str(String),
    /// A string already escaped for a quoted DOT string, such as a record label; it is only put in quotes.
    Escaped(String),
    Number(f64),
    Bool(bool),
}

impl From<&str> for AttributeValue {
    fn from(s: &str) -> Self {
        AttributeValue::Str(s.to_string())
    }
}

impl From<String> for AttributeValue {
    fn from(s: String) -> Self {
        AttributeValue::Str(s)
    }
}

impl From<f64> for AttributeValue {
    fn from(n: f64) -> Self {
        AttributeValue::Number(n)
    }
}

impl From<i32> for AttributeValue {
    fn from(n: i32) -> Self {
        AttributeValue::Number(n.into())
    }
}

impl From<bool> for AttributeValue {
    fn from(b: bool) -> Self {
        AttributeValue::Bool(b)
    }
}

/// Attributes in order; `None` leaves an attribute out (and removes a default when merged over it).
pub type Attributes = IndexMap<String, Option<AttributeValue>>;

/// Attributes from pairs, e.g. `attributes([("splines", "ortho".into())])`.
pub fn attributes<const N: usize>(pairs: [(&str, AttributeValue); N]) -> Attributes {
    pairs
        .into_iter()
        .map(|(k, v)| (k.to_string(), Some(v)))
        .collect()
}

/// `base` with `extra` added to it or replacing its values, like `{ ...base, ...extra }`.
pub fn merge(mut base: Attributes, extra: &Attributes) -> Attributes {
    for (key, value) in extra {
        base.insert(key.clone(), value.clone());
    }
    base
}

static LINE_BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\r?\n").unwrap());
static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static RECORD_SPECIAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[\\{}|<>" ]"#).unwrap());
static PORT_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[A-Za-z_][A-Za-z0-9_]*$").unwrap());

/// A DOT ID as a quoted string, which allows any name. Backslashes are doubled, so labels and tooltips, which
/// interpret escapes such as \N, show them as they are.
pub fn quote_id(id: &str) -> String {
    let escaped = id.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{}\"", LINE_BREAK.replace_all(&escaped, "\\n"))
}

/// An attribute list, e.g. ` [shape="Mrecord", fontsize=10]`; empty when there are no attributes.
pub fn attribute_list(attributes: &Attributes) -> String {
    let items: Vec<String> = attributes
        .iter()
        .filter_map(|(name, value)| value.as_ref().map(|v| format!("{name}={}", value_text(v))))
        .collect();
    if items.is_empty() {
        String::new()
    } else {
        format!(" [{}]", items.join(", "))
    }
}

fn value_text(value: &AttributeValue) -> String {
    match value {
        AttributeValue::Str(s) => quote_id(s),
        AttributeValue::Escaped(s) => format!("\"{s}\""),
        AttributeValue::Number(n) => n.to_string(),
        AttributeValue::Bool(b) => b.to_string(),
    }
}

/// Text of a record field: the characters that structure records ({ } | < >), spaces, which separate tokens,
/// backslashes and quotes are escaped; line breaks become spaces. The result goes into a quoted label as it is, as
/// an escaped value.
pub fn record_text(text: &str) -> String {
    let spaced = WHITESPACE.replace_all(text, " ");
    RECORD_SPECIAL.replace_all(&spaced, "\\$0").into_owned()
}

/// Port names are written without escapes, so only identifiers can be ports.
pub fn is_port_name(name: &str) -> bool {
    PORT_NAME.is_match(name)
}
