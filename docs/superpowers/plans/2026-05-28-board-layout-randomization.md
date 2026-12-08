# Board Layout Randomization Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Add layered default, custom, and fully randomized base-board arrangements for resources, number tokens, and ports without hardcoded JSON defaults.

**Architecture:** Keep `Tile` as the fully initialized gameplay type, and introduce private layout-layer types for setup-time terrain and number placement. Resolve every terrain and number layer through `constants::field::INWARD_SPIRAL_INDICES` before materializing `BoardArrangement`, so Catan setup order is separate from engine topology order. Use fixed port coordinates with default or shuffled port kinds.

**Tech Stack:** Rust 2024, `catan-core`, `serde`, `rand 0.10`, `smallvec`, existing topology primitives.

---

## Rule References

The Catan variable setup rules say to randomize terrain hexes and harbor pieces, place the 18 number tokens in setup order while skipping the desert, and never place a number token on the desert. The same rules allow a fully random number setup, but red number tokens, meaning `6` and `8`, must not be adjacent and may need to be swapped to enforce that. Source: https://catanboard.com/en/rules/almanacST

Colonist's base rules confirm why `6` and `8` are special: after `7`, they are the most likely dice results. Source: https://colonist.io/catan-rules

Apply these rules in core:

- Default arrangement: use the typed default terrain, typed default number tokens, and typed default ports.
- Random arrangement: shuffle terrain, constrained-shuffle number tokens so red tokens are not adjacent, and shuffle port kinds while keeping port coordinates fixed.
- Custom JSON arrangement: accept terrain, number tokens, and port kinds as independent optional layers; missing layers use the default layer.

## File Structure

Modify:

- `catan-core/src/gameplay/constants.rs`
  - Add typed default terrain and port constants under `constants::field`, or add only primitive count/size constants here if the implementation keeps richer types in `field::layout`.
- `catan-core/src/gameplay/field/mod.rs`
  - Add and export the new layout module.
- `catan-core/src/gameplay/field/primitives.rs`
  - Store board tiles as `SmallVec<[Tile; 37]>` instead of `Vec<Tile>`.
  - Make `BoardArrangement::try_build` accept `SmallVec<[Tile; 37]>`.
  - Expand `BoardArrangementError` enough to report bad layer sizes and invalid red adjacency.
- `catan-core/src/gameplay/field/ser.rs`
  - Replace the old combined `tiles` JSON format with layered optional fields.
  - Remove `STANDARD_4P_LAYOUT`.
  - Rename `standard_4p_arrangement()` to `standard_arrangement()`.
- `catan-core/src/gameplay/field/state.rs`
  - Use `standard_arrangement()` for `FieldBuildParam::default()`.
- `catan-core/src/gameplay/field/index.rs`
  - Update test imports from `standard_4p_arrangement` to `standard_arrangement`.

Create:

- `catan-core/src/gameplay/field/layout.rs`
  - Own setup-time terrain types, typed default layers, fixed port positions, default/shuffled ports, materialization, red-number validation, and random arrangement constructors.

## Data Model

Add setup-time terrain, scoped to layout construction:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum TerrainTile {
    Desert,
    Resource { resource: Resource },
}
```

Do not change `Tile::Resource { resource, number }`. The final gameplay board must only contain complete `Tile` values.

Use these inline capacities consistently:

```rust
pub(crate) const BASE_FIELD_SIZE: usize = crate::gameplay::constants::field::DEFAULT_FIELD_SIZE;
pub(crate) const MAX_INLINE_FIELD_SIZE: usize = 37;

pub(crate) type TileLayer = SmallVec<[Tile; MAX_INLINE_FIELD_SIZE]>;
pub(crate) type TerrainLayer = SmallVec<[TerrainTile; MAX_INLINE_FIELD_SIZE]>;
pub(crate) type NumberLayer = SmallVec<[TileNum; BASE_FIELD_SIZE - 1]>;
pub(crate) type PortKindLayer = SmallVec<[PortKind; 16]>;
```

`MAX_INLINE_FIELD_SIZE = 37` matches the existing serde inline capacity and keeps radius-3 boards inline if they are introduced later. The default implementation in this plan still targets the base radius-2 board.

## JSON Shape

Use a new schema because this is a breaking layout format:

```json
{
  "schema": "rusty-catan.layout.v2",
  "id": "custom-layout",
  "radius": 2,
  "order": "inward_spiral_v1",
  "terrain": [
    { "kind": "desert" },
    { "kind": "resource", "resource": "brick" }
  ],
  "numbers": [5, 2, 6],
  "ports": [
    { "kind": "universal" },
    { "kind": "special", "resource": "wheat" }
  ]
}
```

Layer semantics:

- `terrain` is optional. If omitted, use default terrain.
- `numbers` is optional. If omitted, use `NUM_TILES_DEFAULT_ARRANGEMENT`.
- `ports` is optional. If omitted, use default port kinds.
- `terrain` length must equal `DEFAULT_FIELD_SIZE` for radius `2`.
- `numbers` length must equal `DEFAULT_FIELD_SIZE - 1`.
- `ports` length must equal the fixed default port-position count, currently `9`.
- Port JSON specifies only port kinds. Coordinates are fixed in code and zipped with the port kind layer.

## Catan Setup Mapping

Every terrain placement and number placement must use `INWARD_SPIRAL_INDICES` as the only bridge from Catan setup order to engine tile index:

```rust
let setup_index = INWARD_SPIRAL_INDICES[engine_spiral_index];
```

Materialization algorithm:

```rust
let desert_setup_index = terrain
    .iter()
    .position(|tile| matches!(tile, TerrainTile::Desert))
    .ok_or(BoardArrangementError::MissingDesert)?;

let mut tiles = TileLayer::new();
tiles.resize(DEFAULT_FIELD_SIZE, Tile::Desert);

for engine_spiral_index in 0..DEFAULT_FIELD_SIZE {
    let setup_index = INWARD_SPIRAL_INDICES[engine_spiral_index];
    let tile = match terrain[setup_index] {
        TerrainTile::Desert => Tile::Desert,
        TerrainTile::Resource { resource } => {
            let number_index = if setup_index < desert_setup_index {
                setup_index
            } else {
                setup_index - 1
            };
            Tile::Resource {
                resource,
                number: numbers[number_index],
            }
        }
    };
    tiles[engine_spiral_index] = tile;
}
```

This is the "desert skips a beat" behavior. The desert consumes a setup position but does not consume a number token.

## Randomization Design

Random terrain:

- Start from the default `TerrainLayer`.
- Shuffle the full terrain layer, including the desert, in Catan setup order.
- Materialize through `INWARD_SPIRAL_INDICES`.

Random numbers:

- Start from `NUM_TILES_DEFAULT_ARRANGEMENT`.
- Split the number layer into red tokens (`6`, `8`) and non-red tokens.
- Shuffle red tokens and non-red tokens separately.
- Build the list of resource setup positions by walking setup indices `0..DEFAULT_FIELD_SIZE` and skipping the desert.
- Randomly choose exactly four non-adjacent resource positions for red tokens.
- Fill the remaining resource positions with shuffled non-red tokens.
- Convert back into the `NumberLayer` order consumed by the materializer.

The red-position selector should be constrained, not retry-based:

```rust
fn choose_non_adjacent_red_setup_indices<R: Rng + ?Sized>(
    resource_setup_indices: &SmallVec<[usize; 18]>,
    rng: &mut R,
) -> Result<SmallVec<[usize; 4]>, BoardArrangementError>
```

Implementation approach:

- Copy `resource_setup_indices` into a `SmallVec<[usize; 18]>`.
- Shuffle candidate setup indices.
- Use small recursive backtracking to select four candidates.
- Treat two setup indices as adjacent by converting each to its engine hex:
  - `engine_spiral_index = engine_index_for_setup_index(setup_index)`
  - `hex = HexIndex::spiral_to_hex(engine_spiral_index)`
  - adjacent when `hex.distance(&other_hex) == 1`
- Return `CannotPlaceRedNumbers` only if no valid selection exists.

Random ports:

- Store fixed coordinates as `[PortPos; 9]`.
- Store default kinds as `[PortKind; 9]`.
- Shuffle only the `PortKindLayer`.
- Zip fixed positions with shuffled kinds into the existing `PortMap`.

## Task 1: Convert `BoardArrangement` to `SmallVec`

**Files:**

- Modify: `catan-core/src/gameplay/field/primitives.rs`
- Temporarily modify as needed: `catan-core/src/gameplay/field/ser.rs`

Steps:

- [x] Add `use smallvec::SmallVec;` to `primitives.rs`.
- [x] Add `pub(crate) const BOARD_TILES_INLINE: usize = 37;`.
- [x] Add `pub(crate) type BoardTiles = SmallVec<[Tile; BOARD_TILES_INLINE]>;`.
- [x] Change `BoardArrangement.tiles` from `Vec<Tile>` to `BoardTiles`.
- [x] Change `BoardArrangement::try_build` to accept `BoardTiles`.
- [x] Update the current deserializer temporarily with `.collect::<SmallVec<[Tile; 37]>>()` so the crate keeps compiling until the serde rewrite task.
- [x] Run `cargo test -p catan-core gameplay::field`.
- [x] Commit:

```bash
git add catan-core/src/gameplay/field/primitives.rs catan-core/src/gameplay/field/ser.rs
git commit -m "refactor: store board tiles inline"
```

## Task 2: Add typed default layout layers

**Files:**

- Create: `catan-core/src/gameplay/field/layout.rs`
- Modify: `catan-core/src/gameplay/field/mod.rs`

Steps:

- [x] Create `layout.rs` with the layer aliases, `TerrainTile`, and default terrain helpers.
- [x] Define `default_terrain_layer() -> TerrainLayer` by preserving the existing default arrangement's terrain, expressed in Catan setup order. To preserve the old board while switching to setup-order semantics, derive each setup-order entry from the old engine-order default by applying `INWARD_SPIRAL_INDICES`.
- [x] Define `default_number_layer() -> NumberLayer` by collecting `NUM_TILES_DEFAULT_ARRANGEMENT`.
- [x] Define `DEFAULT_PORT_POSITIONS: [PortPos; 9]` with the existing coordinates from the old embedded JSON.
- [x] Define `DEFAULT_PORT_KINDS: [PortKind; 9]` with the existing port kinds.
- [x] Define `ports_from_kinds(kinds: &PortKindLayer) -> Result<PortMap, BoardArrangementError>`.
- [x] Export the module from `field/mod.rs` with `pub mod layout;`.
- [x] Add tests in `layout.rs`:
  - `default_terrain_has_19_tiles_and_one_desert`
  - `default_numbers_have_18_tokens_and_no_seven`
  - `default_ports_have_fixed_positions`
- [x] Run `cargo test -p catan-core gameplay::field::layout`.
- [x] Commit:

```bash
git add catan-core/src/gameplay/field/layout.rs catan-core/src/gameplay/field/mod.rs
git commit -m "feat: add typed board layout layers"
```

## Task 3: Materialize complete tiles from terrain and numbers

**Files:**

- Modify: `catan-core/src/gameplay/field/layout.rs`
- Modify: `catan-core/src/gameplay/field/primitives.rs`

Steps:

- [x] Add `MissingDesert`, `WrongTerrainLayerSize`, `WrongNumberLayerSize`, and `InvalidDesertCount` variants to `BoardArrangementError`.
- [x] Implement `materialize_tiles(terrain: &TerrainLayer, numbers: &NumberLayer) -> Result<BoardTiles, BoardArrangementError>`.
- [x] Implement `standard_arrangement() -> BoardArrangement` in `layout.rs`.
- [x] Keep `standard_arrangement()` infallible by using `.expect("typed default arrangement should be valid")` internally. Validation still lives in `try_standard_arrangement()`.
- [x] Add tests:
  - `materialize_skips_number_token_for_desert`
  - `materialize_uses_inward_spiral_mapping`
  - `standard_arrangement_has_expected_tile_count`
  - `standard_arrangement_has_no_resource_without_number`
- [x] Run `cargo test -p catan-core gameplay::field::layout`.
- [x] Commit:

```bash
git add catan-core/src/gameplay/field/layout.rs catan-core/src/gameplay/field/primitives.rs
git commit -m "feat: materialize layered board layouts"
```

## Task 4: Add red-number adjacency validation

**Files:**

- Modify: `catan-core/src/gameplay/field/layout.rs`
- Modify: `catan-core/src/gameplay/field/primitives.rs`

Steps:

- [x] Add `AdjacentRedNumbers` and `CannotPlaceRedNumbers` variants to `BoardArrangementError`.
- [x] Implement `is_red_number(number: TileNum) -> bool`.
- [x] Implement `has_adjacent_red_numbers(tiles: &BoardTiles) -> bool`.
- [x] Implement `validate_no_adjacent_red_numbers(tiles: &BoardTiles) -> Result<(), BoardArrangementError>`.
- [x] Use `HexIndex::spiral_to_hex(index).neighbors()` to test adjacency and avoid allocating neighbor collections.
- [x] Add tests:
  - `red_number_validator_rejects_adjacent_six_and_eight`
  - `red_number_validator_rejects_adjacent_six_and_six`
  - `red_number_validator_accepts_standard_arrangement`
- [x] Run `cargo test -p catan-core gameplay::field::layout`.
- [x] Commit:

```bash
git add catan-core/src/gameplay/field/layout.rs catan-core/src/gameplay/field/primitives.rs
git commit -m "feat: validate red number spacing"
```

## Task 5: Add full random arrangement construction

**Files:**

- Modify: `catan-core/src/gameplay/field/layout.rs`

Steps:

- [x] Add `random_arrangement<R: Rng + ?Sized>(rng: &mut R) -> Result<BoardArrangement, BoardArrangementError>`.
- [x] Shuffle `default_terrain_layer()` with `SliceRandom::shuffle`.
- [x] Implement `random_balanced_number_layer<R: Rng + ?Sized>(terrain: &TerrainLayer, rng: &mut R) -> Result<NumberLayer, BoardArrangementError>`.
- [x] Implement `choose_non_adjacent_red_setup_indices`.
- [x] Implement `random_port_kinds<R: Rng + ?Sized>(rng: &mut R) -> PortKindLayer`.
- [x] Build the final arrangement with `BoardArrangement::try_build(2, materialized_tiles, randomized_ports)`.
- [x] Add seeded tests using `rand::SeedableRng` and `rand::rngs::SmallRng`:
  - `random_arrangement_preserves_resource_counts`
  - `random_arrangement_preserves_number_counts`
  - `random_arrangement_preserves_port_positions`
  - `random_arrangement_shuffles_port_kinds_with_seed`
  - `random_arrangement_never_has_adjacent_red_numbers_for_many_seeds`
- [x] Run:

```bash
cargo test -p catan-core gameplay::field::layout
```

- [x] Commit:

```bash
git add catan-core/src/gameplay/field/layout.rs
git commit -m "feat: randomize board layouts"
```

## Task 6: Replace JSON serde with optional independent layers

**Files:**

- Modify: `catan-core/src/gameplay/field/ser.rs`
- Modify: `catan-core/src/gameplay/field/state.rs`
- Modify: `catan-core/src/gameplay/field/index.rs`

Steps:

- [x] Replace `LayoutDocumentJsonVal.tiles` with optional `terrain`, `numbers`, and `ports`.
- [x] Replace `LayoutOrderJsonVal::HexSpiralV1` with `LayoutOrderJsonVal::InwardSpiralV1`.
- [x] Change `LAYOUT_SCHEMA` to `"rusty-catan.layout.v2"`.
- [x] Serialize `BoardArrangement` by decomposing complete tiles back into three layers:
  - terrain in setup order
  - number tokens in resource setup order
  - port kinds in fixed port-position order
- [x] During serialization, return a serde error if the arrangement has port coordinates outside the fixed default coordinate set, because v2 JSON intentionally serializes only port kinds.
- [x] Deserialize by resolving each missing layer to its default.
- [x] Validate custom layers:
  - terrain size is 19
  - exactly one desert
  - number size is 18
  - no `7`
  - no adjacent red numbers after materialization
  - port kind count is 9
- [x] Remove `standard_4p_arrangement()` and update every caller to `layout::standard_arrangement()`.
- [x] Update `FieldBuildParam::default()` and field index tests to use `standard_arrangement()`.
- [x] Add serde tests:
  - `layout_deserialization_accepts_empty_layers_and_uses_defaults`
  - `layout_deserialization_accepts_custom_terrain_only`
  - `layout_deserialization_accepts_custom_numbers_only`
  - `layout_deserialization_accepts_custom_ports_only`
  - `layout_deserialization_rejects_adjacent_red_numbers`
  - `arrangement_serializes_with_layout_schema_v2`
- [x] Run:

```bash
cargo test -p catan-core gameplay::field
```

- [x] Commit:

```bash
git add catan-core/src/gameplay/field/ser.rs catan-core/src/gameplay/field/state.rs catan-core/src/gameplay/field/index.rs
git commit -m "feat: support layered board layout json"
```

## Task 7: Remove old names and run full verification

**Files:**

- Search all Rust files for `standard_4p_arrangement`, `STANDARD_4P_LAYOUT`, `HexSpiralV1`, and `"rusty-catan.layout.v1"`.
- Modify every remaining reference or remove dead code.

Steps:

- [x] Run:

```bash
rg -n "standard_4p_arrangement|STANDARD_4P_LAYOUT|HexSpiralV1|rusty-catan\\.layout\\.v1|Vec<.*Tile" catan-core/src
```

- [x] Remove or rename every production reference found by the search.
- [x] Leave hardcoded JSON only inside tests.
- [x] Run:

```bash
cargo fmt
cargo test -p catan-core
```

- [x] If core tests pass, run the wider workspace test suite:

```bash
cargo test
```

- [x] Commit:

```bash
git add catan-core/src docs/superpowers/plans/2026-05-28-board-layout-randomization.md
git commit -m "test: verify board layout randomization"
```

## Public API After Implementation

Expected public functions:

```rust
pub fn standard_arrangement() -> BoardArrangement;

pub fn random_arrangement<R>(
    rng: &mut R,
) -> Result<BoardArrangement, BoardArrangementError>
where
    R: rand::Rng + ?Sized;
```

Expected serde behavior:

```rust
let arrangement = serde_json::from_str::<BoardArrangement>(r#"{
  "schema": "rusty-catan.layout.v2",
  "radius": 2,
  "order": "inward_spiral_v1"
}"#)?;
```

This uses default terrain, default number tokens, and default port kinds.

## Self-Review

- Spec coverage: The plan covers removal of hardcoded production JSON, independent optional JSON layers, default fallbacks, fixed port coordinates with shuffled port kinds, full randomization, red-number adjacency validation, `INWARD_SPIRAL_INDICES` for terrain and numbers, and `SmallVec` use for tile layers.
- Placeholder scan: No task contains a placeholder dependency; each task names exact files, behavior, commands, and expected commits.
- Type consistency: The plan consistently uses setup-time `TerrainTile`, final gameplay `Tile`, `SmallVec` aliases, `standard_arrangement()`, and `random_arrangement()`.
