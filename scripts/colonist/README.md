# Colonist replay checks

This adapter converts omniscient Colonist histories into native events and
compares the engine with the recorded resource hands, bank, pieces, development
cards, port ratios, road lengths, awards, and active-player victory condition.
A separate aggregate-demand oracle checks every harvest. Each game's final
index is also reconstructed from its snapshot and compared with the live index.

## Run

From this checkout, with the supplied archive outside Git:

```sh
python3 scripts/colonist/inventory.py /path/to/games.tar.gz --out tmp/colonist-dataset
python3 scripts/colonist/run_corpus.py --build --games tmp/colonist-dataset/games --out tmp/colonist-full
```

The full runner inspects every JSON file using four disjoint workers, writes
per-game diagnostics and a combined summary, and exits nonzero if any supported
history cannot be converted or has a divergence. `--workers 1` is available for
smaller machines. The extracted archive and full diagnostics stay outside Git.

To export a single game's native checkpoint and journal, including a persistence
round trip:

```sh
python3 scripts/colonist/run.py --build --game-id 154974166 --games tmp/colonist-dataset/games --out tmp/colonist-case
```

Exports rotate the board 60 degrees to match layout.v2's fixed port slots. Normal
corpus comparisons use the original orientation. `analyze_case.py GAME INDEX`
is an independent exhaustive road-trail oracle using the source's edge IDs.
Source indices are zero-based, and include UI-only changes.

## Coverage and limits

The supported subset is a four-player base board with a 10-point target,
discard limit 7, no friendly robber, and mode/extension/scenario/map settings 0.
Recorded rolls are used for both ordinary and balanced dice. Every excluded
record is written with `unsupported_settings` and its actual settings; exclusion
is never counted as a passing replay. Interrupted setup records are replayed as
prefixes, including a settlement with no subsequent road or winner.

This is event replay plus independent state/rule comparison, not complete
command-phase parity. UI actions, chat, and uncompleted trade negotiations are
omitted. Completed trades receive synthetic native session IDs. Card draw
outcomes are taken from the observed purchases; unknown undrawn deck order is
not claimed to be recovered. The replay engine never substitutes predicted
hands for source hands. The diagnostic `--continue-harvest` mode is deliberately
not used for release verification.

Fixes include simultaneous resource-shortage handling, blocked-cycle endpoints,
a single serialized Longest Road owner, active-turn victory, immediate winning
Knights, mandatory maximum-count Road Building, four city pieces, and atomic failed initial
placements/card plays. Legacy compound event forms remain readable. New split
events preserve source boundaries and can be persisted mid-placement.
Live setup now uses separate settlement and road decisions. YOP accepts the
pinned Catanatron fork's atomic one- or two-resource choice; see
[`docs/catanatron.md`](../../docs/catanatron.md) for the executable mapping.

Native regression fixtures under `catan-core/tests/fixtures` cover the original
mismatches and check snapshot reconstruction after every event. The existing
seeded bot golden tests are updated only after full corpus verification.
