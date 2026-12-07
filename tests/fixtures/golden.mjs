// Writes golden.json with dot-bridge-typescript. Copy this file into that project and run:
// golden.json then differs in one place on purpose: user_db_model.json has fields without a type, which the
// TypeScript bridge shows as "undefined" and the Rust bridge leaves out.
//   node golden.mjs ../dot-bridge-rust/tests/fixtures
import fs from 'node:fs';
import { Model, ModelSet } from 'model-algebra-common';
import { DotBridge, DotSetBridge } from './dist/index.js';
const [, , fixtures] = process.argv;
const read = name => JSON.parse(fs.readFileSync(`${fixtures}/${name}`, 'utf-8'));
const set = json => ModelSet.fromJSON(json);
const events = read('events.json');
const shop = ['user', 'delivery_type', 'discount', 'product', 'order'].map(n => read(`shop_database/${n}.json`));
const docs = {
  shop: new DotSetBridge().toTarget(set(shop)),
  events: new DotSetBridge().toTarget(set(events)),
  events_tb: new DotSetBridge({ rankdir: 'TB' }).toTarget(set(events)),
  events_colored: new DotSetBridge({ coloredEdges: true }).toTarget(set(events)),
  shop_colored: new DotSetBridge({ coloredEdges: true }).toTarget(set(shop)),
  shop_options: new DotSetBridge({ graphName: 'shop', fontname: 'Arial', types: false, graphAttributes: { ranksep: 2, splines: 'ortho' }, nodeAttributes: { fontsize: 12 }, edgeAttributes: { color: 'gray' } }).toTarget(set(shop)),
  order: new DotBridge().toTarget(Model.fromJSON(shop[4])),
  odd: new DotSetBridge().toTarget(set([{ metadata: { name: 'Odd {name}', version: '1' }, fields: [{ name: 'a|b <c> "d" \\e', type: 'TEXT' }] }])),
};
for (const name of ['all_types_model.json', 'person_search_model.json', 'user_core_model.json', 'user_db_model.json', 'user_extended_model.json', 'user_core_add_extended.json'])
  docs[name] = new DotBridge().toTarget(Model.fromJSON(read(name)));
fs.writeFileSync(`${fixtures}/golden.json`, JSON.stringify(docs, null, 2));
