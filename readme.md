The `v0.1.0` rules snapshot includes the [Catanatron mapping](docs/catanatron.md) and [Colonist replay verification](docs/colonist-v0.1.md).

# bot training
cargo run -p catan-train -- \
  --iterations 10000 \
  --bots random,ml_linear,ml_deep \
  --logs ./ai_logs

# online game
cargo run -p catan-server -- \
  --port 8080

# pure bot game
scripts/run-bots.sh

# one local TUI player against bots
scripts/run-cli-single.sh

# bot benchmark
cargo run --release --bin catan-bench -- \
  --games 1000 \
  --no-log

# bot benchmark with legal-move counters
cargo run --release --features bench-counters --bin catan-bench -- \
  --games 1000 \
  --no-log

## Local dependency checks

Install the Cargo plugins and enable the Git pre-push hook once per clone.

```sh
cargo install --locked cargo-audit cargo-deny cargo-machete
git config --local core.hooksPath .githooks
```

Git runs the dependency checks on push. Run `.githooks/pre-push` to check manually. GitHub Actions also runs these checks on pull requests and pushes to main.
