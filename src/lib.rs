//! Graphviz DOT diagrams of model-algebra models: one record node per model, edges for foreign keys and OBJECT
//! references. A port of dot-bridge-typescript, with the same output character for character.

mod bridge;
pub mod dot;

pub use bridge::{
    DotBridge, DotBridgeOptions, DotSetBridge, EDGE_LIGHTNESS, EDGE_SATURATION, RankDir, edge_colors, hsl_to_hex,
    type_text,
};
pub use dot::{AttributeValue, Attributes, attribute_list, attributes, quote_id, record_text};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Unsupported(String),
}
