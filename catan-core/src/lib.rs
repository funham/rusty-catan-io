pub mod algorithm;
pub mod common;
pub mod gameplay;
pub mod math;
pub mod topology;

pub use gameplay::constants;
pub use gameplay::game::{
    engine::GameEngine,
    input::{DecisionRequest, DecisionResponse, PlayerCommand},
    output::GameOutput,
    run::{GameResult, RunOptions},
    state::{SetupGameOptions, SetupGameState},
};

/// Whether this build supports domestic trades between players.
pub const DOMESTIC_TRADING_ENABLED: bool = cfg!(domestic_trading = "FULL");
