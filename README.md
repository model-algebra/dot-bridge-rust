# dot-bridge (Rust)

Graphviz DOT diagrams of [model-algebra](https://github.com/model-algebra) models, e.g. the tables of a database.
A port of dot-bridge-typescript; the tests check the output is the same character for character.

```rust
use dot_bridge::{DotBridge, DotBridgeOptions, DotSetBridge, RankDir};
use model_algebra_common::{ModelBridge, ModelSetBridge};

let dot = DotSetBridge::default().to_target(&models)?;           // digraph "models" { ... }
let one = DotBridge::default().to_target(&order_model)?;         // referenced models as dashed boxes
let tb = DotSetBridge::new(DotBridgeOptions { rankdir: RankDir::TB, colored_edges: true, ..Default::default() });
```

Render with `dot -Tsvg models.dot -o models.svg`.

- One Mrecord node per model: the model name (with its schema) on top, then a row per field:
  `name : TYPE * [PK, FK, UQ]`, `*` meaning not null. The description becomes the tooltip.
- Foreign keys: solid edges from the field to the referenced field, labelled with on delete / on update actions.
- OBJECT fields and ARRAYs of OBJECTs: dashed edges to the referenced model, a crow's foot for arrays.
- Models outside the set: dashed boxes.

Options: graph name, rank direction (tables stay vertical in every direction), font, whether to show types, extra
graph/node/edge attributes (merged over the defaults; `None` removes one), and `colored_edges`, which gives every edge
its own hue, spread evenly around the color wheel in the order of a hash of the edge's models.

DOT can't be read back: `to_model()` returns an error.

Tests: `cargo test`; with Graphviz installed every output is also rendered and must give no warnings.
`tests/fixtures/golden.json` was written by the TypeScript bridge (`tests/fixtures/golden.mjs`).
