//! Selection helpers backed by host-provided legal options.
//!
//! Contains pure helpers for board navigation and for deriving selectable settlements,
//! roads, builds, robber targets, and road-building choices from `LegalDecisionOptions`.

use std::collections::BTreeSet;

use crate::field::SelectionStatus;
use catan_core::gameplay::game::projection::{GameProjection, LegalDecisionOptions};
use catan_core::gameplay::primitives::{
    build::{Build, Road},
    dev_card::DevCardUsage,
    player::PlayerId,
    trade::{BankTrade, BankTradeKind},
};
use catan_core::topology::{Hex, HexIndex, Intersection, Path as BoardPath};
use crossterm::event::KeyCode;

use super::input::PartialBuildMode;

pub fn selection_status(is_available: bool) -> SelectionStatus {
    if is_available {
        SelectionStatus::Available
    } else {
        SelectionStatus::Unavailable
    }
}

pub fn move_hex_by_key(current: Hex, key: KeyCode, board_hexes: &BTreeSet<Hex>) -> Hex {
    let next = match key {
        KeyCode::Left => Hex::new(current.q - 1, current.r),
        KeyCode::Right => Hex::new(current.q + 1, current.r),
        KeyCode::Up => Hex::new(current.q, current.r - 1),
        KeyCode::Down => Hex::new(current.q, current.r + 1),
        _ => current,
    };

    if board_hexes.contains(&next) {
        next
    } else {
        current
    }
}

fn board_hexes(model: &GameProjection) -> Vec<Hex> {
    (0..model.public.board.tiles.len())
        .map(HexIndex::spiral_to_hex)
        .collect()
}

pub fn board_hex_set(model: &GameProjection) -> BTreeSet<Hex> {
    board_hexes(model).into_iter().collect()
}

pub fn legal_initial_settlements(legal: &LegalDecisionOptions) -> BTreeSet<Intersection> {
    legal
        .initial_placements
        .iter()
        .map(|placement| placement.settlement_pos())
        .collect()
}

pub fn initial_roads_for_settlement(
    legal: &LegalDecisionOptions,
    settlement: Intersection,
) -> Vec<Road> {
    if !legal.initial_roads.is_empty() {
        return legal.initial_roads.clone();
    }
    legal
        .initial_placements
        .iter()
        .filter_map(|placement| match placement.as_builds() {
            (v, r) if v.vtx == settlement => Some(r),
            _ => None,
        })
        .collect()
}

pub fn legal_builds_for_mode(legal: &LegalDecisionOptions, mode: PartialBuildMode) -> Vec<Build> {
    match mode {
        PartialBuildMode::Settlement => legal.builds.settlements.clone(),
        PartialBuildMode::Road => legal.builds.roads.clone(),
        PartialBuildMode::City => legal.builds.cities.clone(),
    }
}

pub fn knight_hexes(legal: &LegalDecisionOptions) -> BTreeSet<Hex> {
    legal
        .dev_card_usages
        .iter()
        .filter_map(|usage| match usage {
            DevCardUsage::Knight { rob_hex, .. } => Some(*rob_hex),
            _ => None,
        })
        .collect()
}

pub fn knight_rob_targets(legal: &LegalDecisionOptions, hex: Hex) -> Vec<PlayerId> {
    legal
        .dev_card_usages
        .iter()
        .filter_map(|usage| match usage {
            DevCardUsage::Knight {
                rob_hex,
                robbed_id: Some(robbed_id),
            } if *rob_hex == hex => Some(*robbed_id),
            _ => None,
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub fn roadbuild_first_options(legal: &LegalDecisionOptions) -> Vec<Build> {
    legal
        .dev_card_usages
        .iter()
        .filter_map(|usage| match usage {
            DevCardUsage::RoadBuild([first, _]) | DevCardUsage::RoadBuildOne(first) => Some(*first),
            _ => None,
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|pos| Build::Road(Road { path: pos }))
        .collect()
}

pub fn roadbuild_second_options(legal: &LegalDecisionOptions, first: BoardPath) -> Vec<Build> {
    legal
        .dev_card_usages
        .iter()
        .filter_map(|usage| match usage {
            DevCardUsage::RoadBuild([candidate_first, second]) if *candidate_first == first => {
                Some(*second)
            }
            _ => None,
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|pos| Build::Road(Road { path: pos }))
        .collect()
}

pub fn ordered_bank_trades_for_menu(legal: &LegalDecisionOptions) -> Vec<BankTrade> {
    let mut options = legal.bank_trades.clone();
    options.sort_by_key(|trade| (bank_trade_menu_priority(trade.kind), trade.give, trade.take));
    options
}

fn bank_trade_menu_priority(kind: BankTradeKind) -> u8 {
    match kind {
        BankTradeKind::PortSpecific => 0,
        BankTradeKind::PortGeneric => 1,
        BankTradeKind::BankGeneric => 2,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crossterm::event::KeyCode;

    use catan_core::gameplay::primitives::{
        resource::Resource,
        trade::{BankTrade, BankTradeKind},
    };

    use super::{Hex, move_hex_by_key, ordered_bank_trades_for_menu};

    fn hex_set(hexes: impl IntoIterator<Item = Hex>) -> BTreeSet<Hex> {
        hexes.into_iter().collect()
    }

    #[test]
    fn hex_arrow_navigation_changes_q_and_r_coordinates() {
        let board = hex_set([
            Hex::new(0, 0),
            Hex::new(1, 0),
            Hex::new(-1, 0),
            Hex::new(0, -1),
            Hex::new(0, 1),
        ]);

        assert_eq!(
            move_hex_by_key(Hex::new(0, 0), KeyCode::Right, &board),
            Hex::new(1, 0)
        );
        assert_eq!(
            move_hex_by_key(Hex::new(0, 0), KeyCode::Left, &board),
            Hex::new(-1, 0)
        );
        assert_eq!(
            move_hex_by_key(Hex::new(0, 0), KeyCode::Up, &board),
            Hex::new(0, -1)
        );
        assert_eq!(
            move_hex_by_key(Hex::new(0, 0), KeyCode::Down, &board),
            Hex::new(0, 1)
        );
    }

    #[test]
    fn hex_arrow_navigation_stays_on_board() {
        let board = hex_set([Hex::new(0, 0)]);

        assert_eq!(
            move_hex_by_key(Hex::new(0, 0), KeyCode::Right, &board),
            Hex::new(0, 0)
        );
    }

    #[test]
    fn bank_trade_menu_orders_ports_before_bank_trades() {
        let legal = catan_core::gameplay::game::projection::LegalDecisionOptions {
            bank_trades: vec![
                BankTrade {
                    give: Resource::Brick,
                    take: Resource::Wood,
                    kind: BankTradeKind::BankGeneric,
                },
                BankTrade {
                    give: Resource::Ore,
                    take: Resource::Wheat,
                    kind: BankTradeKind::PortGeneric,
                },
                BankTrade {
                    give: Resource::Wood,
                    take: Resource::Ore,
                    kind: BankTradeKind::PortSpecific,
                },
                BankTrade {
                    give: Resource::Brick,
                    take: Resource::Ore,
                    kind: BankTradeKind::PortSpecific,
                },
            ],
            ..Default::default()
        };

        let ordered = ordered_bank_trades_for_menu(&legal)
            .into_iter()
            .map(|trade| trade.kind)
            .collect::<Vec<_>>();

        assert_eq!(
            ordered,
            vec![
                BankTradeKind::PortSpecific,
                BankTradeKind::PortSpecific,
                BankTradeKind::PortGeneric,
                BankTradeKind::BankGeneric,
            ]
        );
    }
}
