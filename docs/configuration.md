# Configuration

There are two match config families.

## Runtime configs

Runtime configs live under `catan-runtime/data/configurations/` and are for
pure bot matches. Their `players` array accepts only:

- `{ "kind": "lazy" }`
- `{ "kind": "greedy" }`
- `{ "kind": "random" }`

## Remote configs

Remote configs live under `catan-remote/data/configurations/` and are for games
with remote TUI clients. Their `players` array accepts:

- `{ "kind": "remote" }`
- bot entries accepted by runtime

Remote `observers` accepts TUI observer entries such as `tui_omniscient`,
`tui_player`, and `tui_snapshot`.

## Shared fields

Both config families support:

- `initial`
- `field`
- `dice`
- `limits`
- `logging`
- `persistence`

Relative paths are resolved from the config file directory.

## Domestic trading at build time

Set `DOMESTIC_TRADING` when invoking Cargo:

| Value | Behavior |
| --- | --- |
| `FULL` (default) | Enables domestic trade offers, responses, counteroffers, and completion. |
| `OFF` | Removes domestic trading from gameplay, bots, and the terminal UI. Bank and port trades remain available. |

For example, build the workspace with domestic trading disabled:

```sh
DOMESTIC_TRADING=OFF cargo build --workspace --release
```

Build the server and its terminal clients with the same setting. An `OFF`
build rejects replay events that use domestic trading and snapshots with
pending domestic trade decisions. Use a `FULL` build to resume or replay
those games.
