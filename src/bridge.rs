use std::collections::HashSet;

use model_algebra::to_model_data;
use model_algebra_common::{
    Field, Model, ModelBridge, ModelSet, ModelSetBridge, TableConstraintType,
};
use serde_json::{Map, Value};

use crate::Error;
use crate::dot::{
    AttributeValue, Attributes, attribute_list, attributes, is_port_name, merge, quote_id,
    record_text,
};

/// Direction of the graph: the way edges go from rank to rank.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RankDir {
    #[default]
    LR,
    RL,
    TB,
    BT,
}

impl RankDir {
    pub fn as_str(self) -> &'static str {
        match self {
            RankDir::LR => "LR",
            RankDir::RL => "RL",
            RankDir::TB => "TB",
            RankDir::BT => "BT",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DotBridgeOptions {
    /// Name of the digraph; default "models", or the model name for one model.
    pub graph_name: Option<String>,
    /// Direction of the graph (default LR). Tables are drawn vertically in every direction.
    pub rankdir: RankDir,
    /// Font of the whole graph (default Helvetica).
    pub fontname: String,
    /// Show field types (default true).
    pub types: bool,
    /// Extra attributes of the graph, of all nodes and of all edges, added to or replacing the defaults.
    pub graph_attributes: Attributes,
    pub node_attributes: Attributes,
    pub edge_attributes: Attributes,
    /// Give every edge its own color (default false): hues are spread evenly around the color wheel, with the same
    /// high saturation and lightness, so edges are distinguishable and stand out on white. See [`edge_colors`].
    pub colored_edges: bool,
}

impl Default for DotBridgeOptions {
    fn default() -> Self {
        DotBridgeOptions {
            graph_name: None,
            rankdir: RankDir::LR,
            fontname: "Helvetica".into(),
            types: true,
            graph_attributes: Attributes::new(),
            node_attributes: Attributes::new(),
            edge_attributes: Attributes::new(),
            colored_edges: false,
        }
    }
}

/// Saturation and lightness of colored edges, in HSL.
pub const EDGE_SATURATION: f64 = 0.85;
pub const EDGE_LIGHTNESS: f64 = 0.4;

/// Words of foreign key actions, as the model format names them.
fn fk_action(action: &str) -> &str {
    match action {
        "cascade" => "cascade",
        "setNull" => "set null",
        "setDefault" => "set default",
        "restrict" => "restrict",
        "noAction" => "no action",
        other => other,
    }
}

struct Reference {
    from: String,
    port: String,
    to: String,
    field: Option<String>,
    attributes: Attributes,
}

/// A Graphviz DOT digraph of a set of models, e.g. the tables of a database: one Mrecord node per model with the
/// model name on top and the fields below it, and edges from fields to what they reference.
///
/// - **Fields:** `name : TYPE * [PK, FK, UQ]`, where `*` means not null; PK is a primary key (of the field or of a
///   table constraint), FK a foreign key, UQ a unique field.
/// - **Foreign keys:** solid edges from the field to the referenced field, labelled with their on delete / on update
///   actions.
/// - **OBJECT fields** and **ARRAYs of OBJECTs:** dashed edges from the field to the referenced model, with a crow's
///   foot for arrays.
/// - **References outside the set** go to dashed boxes with the name of the referenced model.
///
/// Render it with e.g. `dot -Tsvg models.dot -o models.svg`. DOT is a picture of the models and can't be read back:
/// `to_model()` fails.
#[derive(Debug, Clone, Default)]
pub struct DotSetBridge {
    pub options: DotBridgeOptions,
}

impl DotSetBridge {
    pub fn new(options: DotBridgeOptions) -> Self {
        DotSetBridge { options }
    }

    /// The digraph of the models.
    pub fn graph(&self, models: &[Model], graph_name: &str) -> String {
        let models: Vec<Model> = models.iter().map(to_model_data).collect();
        let rankdir = self.options.rankdir;
        let fontname = self.options.fontname.as_str();
        let find = |name: &str| models.iter().find(|m| m.name() == name);
        let references: Vec<Reference> = models
            .iter()
            .flat_map(|m| self.references(m, &find))
            .collect();
        let mut missing: Vec<&str> = Vec::new();
        for reference in &references {
            if find(&reference.to).is_none() && !missing.contains(&reference.to.as_str()) {
                missing.push(&reference.to);
            }
        }

        let graph = merge(
            attributes([
                ("rankdir", rankdir.as_str().into()),
                ("fontname", fontname.into()),
                ("nodesep", 0.4.into()),
                ("ranksep", 1.2.into()),
            ]),
            &self.options.graph_attributes,
        );
        let node = merge(
            attributes([
                ("shape", "Mrecord".into()),
                ("fontname", fontname.into()),
                ("fontsize", 10.into()),
            ]),
            &self.options.node_attributes,
        );
        let edge = merge(
            attributes([("fontname", fontname.into()), ("fontsize", 8.into())]),
            &self.options.edge_attributes,
        );
        let mut lines = vec![
            format!("digraph {} {{", quote_id(graph_name)),
            format!("\tgraph{};", attribute_list(&graph)),
            format!("\tnode{};", attribute_list(&node)),
            format!("\tedge{};", attribute_list(&edge)),
            String::new(),
        ];
        lines.extend(
            models
                .iter()
                .map(|m| format!("\t{};", self.node(m, rankdir))),
        );
        let boxed = attributes([("shape", "box".into()), ("style", "dashed".into())]);
        lines.extend(
            missing
                .iter()
                .map(|name| format!("\t{}{};", quote_id(name), attribute_list(&boxed))),
        );
        let colors: Vec<Option<String>> = if self.options.colored_edges {
            let pairs: Vec<(&str, &str)> = references
                .iter()
                .map(|r| (r.from.as_str(), r.to.as_str()))
                .collect();
            edge_colors(&pairs).into_iter().map(Some).collect()
        } else {
            vec![None; references.len()]
        };
        if !references.is_empty() {
            lines.push(String::new());
            lines.extend(
                references
                    .iter()
                    .zip(colors)
                    .map(|(r, color)| format!("\t{};", Self::edge(r, color))),
            );
        }
        lines.push("}".into());
        lines.push(String::new());
        lines.join("\n")
    }

    /// The node of a model. Fields of a record are laid out across the graph direction, so in LR and RL graphs the
    /// top level of the label is vertical, and in TB and BT graphs it is wrapped in braces to make it vertical.
    pub fn node(&self, model: &Model, rankdir: RankDir) -> String {
        let metadata = &model.metadata;
        let keys = primary_key_fields(model);
        let title = match &metadata.schema {
            Some(schema) => format!("{schema}.{}", metadata.name),
            None => metadata.name.clone(),
        };
        let mut rows = vec![record_text(&title)];
        for (index, field) in model.fields.iter().enumerate() {
            rows.push(format!(
                "<{}> {}\\l",
                port_name(field, index),
                record_text(&self.field_text(field, &keys))
            ));
        }
        let label = match rankdir {
            RankDir::LR | RankDir::RL => rows.join("|"),
            RankDir::TB | RankDir::BT => format!("{{{}}}", rows.join("|")),
        };
        let mut attrs = Attributes::new();
        attrs.insert("label".into(), Some(AttributeValue::Escaped(label)));
        attrs.insert(
            "tooltip".into(),
            metadata.description.clone().map(AttributeValue::Str),
        );
        format!("{}{}", quote_id(&metadata.name), attribute_list(&attrs))
    }

    /// The row of a field: name, type, not null and key markers.
    pub fn field_text(&self, field: &Field, primary_keys: &HashSet<String>) -> String {
        let primary_key = field.is_primary_key() || primary_keys.contains(&field.name);
        let mut markers = Vec::new();
        if primary_key {
            markers.push("PK");
        }
        if foreign_key_of(field).is_some() {
            markers.push("FK");
        }
        if field.constraint("unique") == Some(&Value::Bool(true)) && !primary_key {
            markers.push("UQ");
        }
        let mut text = field.name.clone();
        // Fields of partial models may have no type
        if self.options.types && !field.kind.is_empty() {
            text.push_str(&format!(
                " : {}",
                type_text(&field.kind, field.parameters.as_ref())
            ));
        }
        if primary_key || field.nullable() == Some(false) {
            text.push_str(" *");
        }
        if !markers.is_empty() {
            text.push_str(&format!(" [{}]", markers.join(", ")));
        }
        text
    }

    fn references<'a>(
        &self,
        model: &Model,
        find: &dyn Fn(&str) -> Option<&'a Model>,
    ) -> Vec<Reference> {
        let from = model.name().to_string();
        let mut references = Vec::new();
        for (index, field) in model.fields.iter().enumerate() {
            let port = port_name(field, index);
            if let Some(fk) = foreign_key_of(field)
                && let Some(to) = fk.get("ref").and_then(Value::as_str)
            {
                let target_field = fk.get("field").and_then(Value::as_str);
                let field_port = find(to).and_then(|target| {
                    target
                        .fields
                        .iter()
                        .enumerate()
                        .find(|(_, f)| Some(f.name.as_str()) == target_field)
                        .map(|(i, f)| port_name(f, i))
                });
                let actions: Vec<String> = [("onDelete", "on delete"), ("onUpdate", "on update")]
                    .iter()
                    .filter_map(|(key, words)| {
                        fk.get(*key)
                            .and_then(Value::as_str)
                            .map(|a| format!("{words} {}", fk_action(a)))
                    })
                    .collect();
                let mut attrs = Attributes::new();
                attrs.insert(
                    "label".into(),
                    (!actions.is_empty()).then(|| actions.join(", ").into()),
                );
                references.push(Reference {
                    from: from.clone(),
                    port,
                    to: to.to_string(),
                    field: field_port,
                    attributes: attrs,
                });
                continue;
            }
            if let Some((to, many)) = object_ref_of(field) {
                let mut attrs = attributes([("style", "dashed".into())]);
                attrs.insert("arrowhead".into(), many.then(|| "crow".into()));
                references.push(Reference {
                    from: from.clone(),
                    port,
                    to,
                    field: None,
                    attributes: attrs,
                });
            }
        }
        references
    }

    fn edge(reference: &Reference, color: Option<String>) -> String {
        let target = match &reference.field {
            Some(field) => format!("{}:{}", quote_id(&reference.to), quote_id(field)),
            None => quote_id(&reference.to),
        };
        let mut attrs = reference.attributes.clone();
        attrs.insert("color".into(), color.clone().map(AttributeValue::Str));
        attrs.insert("fontcolor".into(), color.map(AttributeValue::Str));
        format!(
            "{}:{} -> {target}{}",
            quote_id(&reference.from),
            quote_id(&reference.port),
            attribute_list(&attrs)
        )
    }
}

impl ModelSetBridge for DotSetBridge {
    type Target = String;
    type Error = Error;

    fn to_target(&self, models: &ModelSet) -> Result<String, Error> {
        Ok(self.graph(
            &models.to_vec(),
            self.options.graph_name.as_deref().unwrap_or("models"),
        ))
    }

    fn to_model(&self, _dot: &String) -> Result<ModelSet, Error> {
        Err(Error::Unsupported(
            "DotSetBridge::to_model() is not supported: DOT doesn't hold the whole model".into(),
        ))
    }
}

/// A Graphviz DOT digraph of one model: its node, and dashed boxes for the models it references. See
/// [`DotSetBridge`].
#[derive(Debug, Clone, Default)]
pub struct DotBridge {
    set: DotSetBridge,
}

impl DotBridge {
    pub fn new(options: DotBridgeOptions) -> Self {
        DotBridge {
            set: DotSetBridge::new(options),
        }
    }
}

impl ModelBridge for DotBridge {
    type Target = String;
    type Error = Error;

    fn to_target(&self, model: &Model) -> Result<String, Error> {
        let name = self
            .set
            .options
            .graph_name
            .clone()
            .unwrap_or_else(|| model.name().to_string());
        Ok(self.set.graph(std::slice::from_ref(model), &name))
    }

    fn to_model(&self, _dot: &String) -> Result<Model, Error> {
        Err(Error::Unsupported(
            "DotBridge::to_model() is not supported: DOT doesn't hold the whole model".into(),
        ))
    }
}

/// Foreign key of the field; `foreign_key` is accepted as a legacy alias of `foreignKey`.
fn foreign_key_of(field: &Field) -> Option<&Map<String, Value>> {
    field
        .constraint("foreignKey")
        .or_else(|| field.constraint("foreign_key"))
        .and_then(Value::as_object)
}

/// The model an OBJECT field, or an ARRAY of OBJECTs, holds, and whether it holds many.
fn object_ref_of(field: &Field) -> Option<(String, bool)> {
    let parameters = field.parameters.as_ref()?;
    if field.kind == "OBJECT"
        && let Some(r) = parameters.get("ref").and_then(Value::as_str)
    {
        return Some((r.to_string(), false));
    }
    let items = parameters.get("items")?;
    if field.kind == "ARRAY"
        && items.get("type").and_then(Value::as_str) == Some("OBJECT")
        && let Some(r) = items.pointer("/parameters/ref").and_then(Value::as_str)
    {
        return Some((r.to_string(), true));
    }
    None
}

/// Fields of primary key table constraints.
fn primary_key_fields(model: &Model) -> HashSet<String> {
    model
        .constraints
        .iter()
        .filter(|c| c.kind == TableConstraintType::PrimaryKey)
        .flat_map(|c| c.fields.iter().flatten().cloned())
        .collect()
}

/// The port of a field: its name, or f<index> for names that can't be ports.
fn port_name(field: &Field, index: usize) -> String {
    if is_port_name(&field.name) {
        field.name.clone()
    } else {
        format!("f{index}")
    }
}

fn number_text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// A type with its parameters: STRING(100), DECIMAL(10,2), OBJECT(Address), ARRAY(INT32).
pub fn type_text(kind: &str, parameters: Option<&Map<String, Value>>) -> String {
    let empty = Map::new();
    let parameters = parameters.unwrap_or(&empty);
    match kind {
        "STRING" => match parameters.get("length") {
            Some(length) => format!("STRING({})", number_text(length)),
            None => "STRING".into(),
        },
        "DECIMAL" => match parameters.get("precision") {
            Some(precision) => {
                let mut parts = vec![number_text(precision)];
                if let Some(scale) = parameters.get("scale") {
                    parts.push(number_text(scale));
                }
                format!("DECIMAL({})", parts.join(","))
            }
            None => "DECIMAL".into(),
        },
        "TIME" | "DATETIME" | "TIMESTAMP" | "TIMESTAMP_TZ" | "DURATION" => {
            match parameters.get("precision") {
                Some(precision) => format!("{kind}({})", number_text(precision)),
                None => kind.to_string(),
            }
        }
        "OBJECT" => match parameters.get("ref").and_then(Value::as_str) {
            Some(r) => format!("OBJECT({r})"),
            None => "OBJECT".into(),
        },
        "ARRAY" | "RANGE" => match parameters
            .get("items")
            .and_then(|i| i.get("type"))
            .and_then(Value::as_str)
        {
            Some(item_kind) => {
                let item_parameters = parameters["items"]
                    .get("parameters")
                    .and_then(Value::as_object);
                format!("{kind}({})", type_text(item_kind, item_parameters))
            }
            None => kind.to_string(),
        },
        other => other.to_string(),
    }
}

/// Colors of N edges, in the order of the edges: the edges are sorted by a hash of their source and target model
/// names, and the i-th of them gets the hue i/N of the color wheel, with EDGE_SATURATION and EDGE_LIGHTNESS. The hash
/// spreads the edges of one model over the wheel, so neighbouring edges seldom get neighbouring hues, and the colors
/// depend only on the edges, not on the order of the models. Edges with the same hash keep their order.
pub fn edge_colors(edges: &[(&str, &str)]) -> Vec<String> {
    let mut order: Vec<(usize, u32)> = edges
        .iter()
        .enumerate()
        .map(|(i, (from, to))| (i, fnv1a(&format!("{from}\u{0}{to}"))))
        .collect();
    order.sort_by_key(|&(index, hash)| (hash, index));
    let mut colors = vec![String::new(); edges.len()];
    for (rank, (index, _)) in order.into_iter().enumerate() {
        colors[index] = hsl_to_hex(
            rank as f64 / edges.len() as f64,
            EDGE_SATURATION,
            EDGE_LIGHTNESS,
        );
    }
    colors
}

/// 32-bit FNV-1a hash of the UTF-16 code units of a string.
fn fnv1a(text: &str) -> u32 {
    let mut hash: u32 = 0x811c9dc5;
    for unit in text.encode_utf16() {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(0x01000193);
    }
    hash
}

/// An HSL color, hue in turns and saturation and lightness from 0 to 1, as #rrggbb.
pub fn hsl_to_hex(hue: f64, saturation: f64, lightness: f64) -> String {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let channel = |n: f64| {
        let k = (n + hue * 12.0) % 12.0;
        let value = lightness - chroma / 2.0 * (-1.0f64).max((k - 3.0).min(9.0 - k).min(1.0));
        // Math.round of JavaScript: halves go up
        format!("{:02x}", (value * 255.0 + 0.5).floor() as i64)
    };
    format!("#{}{}{}", channel(0.0), channel(8.0), channel(4.0))
}
