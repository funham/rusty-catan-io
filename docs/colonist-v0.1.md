# v0.1.0 Colonist verification

Base: `f869720d4340ed93cd6cf678aff505a8d0437cff`. Initial rule fixes: `35e12e6`; v0.1.0 rules and mapping: `cfbcfd2`.
Archive SHA-256: `fd8960ea49eec5c72cd281a9d77c58060f22b154a5181e6fca680b56deedf8a6`.

## Full corpus result

All **43,947** archive files were inspected, covering **20,982,856** source
state changes. **40,991 supported histories replayed with zero divergences**.
The **2,956** remaining files have unsupported player counts, modes, expansions,
or custom settings and are recorded explicitly as `unsupported_settings`.
Interrupted setup histories are replayed as source prefixes, including the
unpaired settlement; no missing road or winner is invented.

The strict run applied **17,251,734 native events**
and checked **19,802,147 equivalent boundaries**.
The aggregate-demand harvest oracle also agreed with every examined roll.
Final snapshot reconstruction agreed with the live index for every replay.

Corpus result fingerprint (SHA-256 of canonical per-file diagnostics):
`e1496c070fc6b7afd4e0cfe53851144acd7a1572c6f8ce6f2f6e8791017b5b91`.

## Corrections

- Aggregate resource demand before paying harvests. Withhold a scarce resource
  when multiple recipients cannot all be paid; pay the remaining cards to a
  sole claimant.
- Allow a blocked cycle to use its two ends at the same physical opponent
  intersection without passing through it.
- Keep one serialized Longest Road owner in board state. Derived indexes,
  card effects and snapshot reconstruction use that authoritative owner.
- Check victory for the active player, including the beginning of their turn.
  An off-turn award transfer must not select the wrong winner (game 189800944).
- Consume a winning Knight and finish before asking for a robber move.
- Require two Road Building placements when legally possible, otherwise the
  maximum possible (one or zero). Check victory after each road and stop on
  immediate victory. Keep existing compound event forms readable.
- Split live setup into settlement and road decisions; grant second-round
  resources at settlement time. Preserve incomplete setup and legacy events.
- Match Catanatron's atomic one- or two-resource YOP action, including its
  bank-shortage choices. See [the executable mapping](catanatron.md).
- Exclude empty bank resources consistently from trade-option enumeration,
  counts and indexed lookup; random bots use the shared generator.
- Enforce four city pieces; failed initial placements and unavailable card
  plays leave state intact.

Six source-derived native fixtures exercise award persistence, blocked loops,
winning Knights, partial Road Building, off-turn victory, and incomplete setup.
Their tests rebuild the index from a snapshot after every event. Additional
command-level tests cover mandatory Road Building counts, immediate road
victory, one-resource YOP, and split setup with a snapshot between decisions.

## Golden refresh

After the full corpus passed, the 1-, 5-, and 100-game seeded bot summaries were
repeated and checked for determinism. Their existing assertions remain valid
for v0.1.0; the corpus fingerprint is refreshed for the extra split setup events.
Every greedy batch still produces only wins, with no action rejections.
Free Road Building placements now contribute to the physical build counter.
The machine-readable baselines are in `catan-runtime/data/regressions`.

## Reproduce

```sh
python3 scripts/colonist/inventory.py /path/to/games.tar.gz --out tmp/colonist-dataset
python3 scripts/colonist/run_corpus.py --build --games tmp/colonist-dataset/games --out tmp/colonist-full --golden catan-runtime/data/regressions/colonist_v01.json
cargo test --workspace
cargo test -p catan-runtime --bin catan-bench -- --include-ignored
```

This verification covers event replay and independent state/rule comparisons.
It does not establish complete decision-token/command-phase parity and does not
add support for the excluded variants. Undrawn development-card order is not
recovered; recorded purchases determine the draw outcomes.

## Final checks

`cargo test --workspace` passed. The normally ignored 5- and 100-game bot guards
also passed with `cargo test -p catan-runtime --bin catan-bench -- --include-ignored`.
The full strict corpus report matches the frozen corpus counts and fingerprint.
An additional 1,000-game random-bot run produced 976 wins, 24 configured
turn-limit results, zero interruptions, and zero action rejections. The mapping
tests verify all action-index round trips and all BASE node/edge IDs against a
fixture generated with the pinned upstream map functions.
