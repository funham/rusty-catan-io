# Catanatron mapping

The executable mapping is `catan_runtime::catanatron`, implemented in
[`catan-runtime/src/catanatron.rs`](../catan-runtime/src/catanatron.rs).
It targets the BASE map of [CarterLagasse/catanatron-agents at
42315bf](https://github.com/CarterLagasse/catanatron-agents/tree/42315bfbd5446b0b6472bd55ca07c5b5ee6bdca7).
The upstream contracts are `models/actions.py`, `models/map.py`,
`jax_rl/topology.py`, and `jax_rl/bridge.py` under `catanatron/catanatron`.

This is a tested topology/action codec and complete-card-plan mapping. Running a
Python bot or trained checkpoint still requires an observation/inference runner
and a coordinator for successive decisions. No checkpoint has been run against
this engine as part of this release.

## Values and board IDs

| Value | Catanatron order or representation | Rust mapping |
| --- | --- | --- |
| Resources | WOOD, BRICK, SHEEP, WHEAT, ORE | `RESOURCES`, `resource`, `resource_id` |
| Development cards | KNIGHT, YEAR_OF_PLENTY, MONOPOLY, ROAD_BUILDING, VICTORY_POINT | `DEV_CARDS`, `dev_card`, `dev_card_id` |
| Coordinates | Cube `(x,y,z)`, sum zero | Axial `q=x, r=z`; `cube`, `axial` |
| Land tiles | BASE insertion order, 0–18 | `Topology::tile`, `tile_id` |
| Nodes | BASE node IDs, 0–53 | `Topology::node`, `node_id` |
| Edges | Sorted `(min_node,max_node)`, 0–71 | `Topology::edge`, `edge_id`, `edge_nodes` |
| Seats | Index in upstream `state.colors` | Keep that order when assigning `PlayerId` |
| Robber victim | Relative seat offset; zero means no victim | `(victim + players - actor) % players` |

Do not cast Rust enum discriminants to upstream indices. Rust's resource order
and spiral hex indices differ. Apply tile resources/numbers through `tile_id`,
and ports through their mapped endpoint nodes; port arrays are not interchangeable.
Custom maps and differently rotated layouts need their own explicit mapping.

## Decisions and sequencing

| Rust operation | Normalized Catanatron action(s) | Contract |
| --- | --- | --- |
| `InitialSettlement` | `BuildSettlement(node)` | Submit with the current settlement token |
| `InitialRoad` | `BuildRoad(edge)` | Separate token after settlement; road must touch it |
| Settlement/city/road build | Corresponding build action | `build_action` / `build` |
| Roll/end turn/buy development card | `Roll` / `EndTurn` / `BuyDevCard` | Select the native command for the current phase |
| YOP pair or single | `YearOfPlenty([resource, ...])` | One atomic choice, matching upstream |
| Monopoly | `Monopoly(resource)` | One atomic choice |
| Knight | `PlayKnight`, then `MoveRobber` | `dev_plan` / `dev_usage` translate a complete plan |
| Road Building | `PlayRoadBuilding`, then 0–2 `BuildRoad` actions | Engine requires maximum legal count, except immediate victory |
| `DiscardHalf(bundle)` | Repeated `Discard(resource)` | `discard_plan` / `discard_bundle`; validate required count in engine |
| Bank trade | `MaritimeTrade { give, take }` | `bank_trade` selects best rate from host legal options |
| Ordinary robber movement and victim | One upstream `MoveRobber` | Native movement may open a second victim decision; use its fresh token |
| Domestic trade negotiation | No JAX action index | Unsupported by upstream's JAX codec; retain native trade API |

`dev_usage` verifies plan structure and identifiers; legality remains the core
engine's responsibility. In particular it does not authorize a one-road or
zero-road plan. A coordinator must collect all upstream sub-decisions against a
private candidate state before submitting a native compound card command. For
ordinary robber movement, resolve the victim only after the engine requests it.
Do not reuse a closed decision token or invent a victim. Terminal victory can
truncate a Knight or Road Building resolution before later choices.

Setup is now two live decisions, with second-round resources granted when the
settlement is placed. Compound setup commands/events remain readable for old
snapshots and journals. YOP intentionally stays atomic: upstream does **not**
request two successive resource selections. Its one-resource options are exposed
when an attempted pair is unavailable, including an exhausted other resource.
The Rust legal generator reproduces this behavior and tests all 243 bank
availability patterns with counts 0, 1, and 2.

## JAX action indices (BASE)

| Indices | Action |
| --- | --- |
| 0–4 | Roll, end turn, buy dev, play Knight, play Road Building |
| 5–9 | Discard resource |
| 10–81 | Build road |
| 82–135 | Build settlement |
| 136–189 | Build city |
| 190–204 | YOP unordered pairs in resource order |
| 205–209 | YOP single resources |
| 210–214 | Monopoly resource |
| 215 through `214 + 19P` | Robber: tile first, then relative victim offset |
| `215 + 19P` through `234 + 19P` | Maritime: ordered unequal resource pairs |

`Action::encode/decode` cover all 311 four-player indices (273 for two players,
292 for three). These numbers encode choices, not legality; construct a legal
mask using the host's legal decisions. Choose a checkpoint trained for the same
player count, observation schema, and rules. Upstream's packaged 1v1 policies do
not become four-player policies by changing the action count. Align victory
target, turn limit (Rust defaults to 500; upstream commonly uses 1000), dice
model, and trade support before comparing results. Observations must expose only
the player's own exact cards, opponent card counts, and deck size; never expose
hidden opponent cards or future deck order to inference.

Run mapping and sequencing regressions with `cargo test -p catan-runtime catanatron`
and `cargo test -p catan-core --lib`.
