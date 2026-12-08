// catan-core::algorithm
// ---
// a module for storing implementations of algorithms
// that are used repeatedly across the codebase,
// using minimal abstraction level.

use std::collections::BTreeMap;

use crate::{
    common::SmallSet,
    gameplay::{
        constants::capacities::PLAYER_PORTS_INLINE,
        game::{event::ResourceDistribution, state::GameState},
        primitives::{
            PortKind, Tile,
            build::{BoardBuildData, PlayerBuildData},
            player::{PlayerDataContainer, PlayerId},
        },
    },
    math::dice::TileNum,
    topology::{Hex, Intersection},
};

pub fn player_order_from(
    start_id: PlayerId,
    player_count: usize,
) -> impl Iterator<Item = PlayerId> {
    (start_id.index()..player_count)
        .chain(0..start_id.index())
        .map(|id| PlayerId::try_from(id).expect("player count should fit in u8"))
}

pub fn is_player_on_hex(hex: Hex, builds: &PlayerBuildData) -> bool {
    builds
        .establishments
        .iter()
        .any(|establishment| establishment.vtx.as_arr().contains(&hex))
}

pub fn players_on_hex<'a>(
    hex: Hex,
    builds: impl Iterator<Item = &'a PlayerBuildData>,
) -> impl Iterator<Item = PlayerId> {
    builds
        .enumerate()
        .filter(move |&(_, builds)| is_player_on_hex(hex, builds))
        .map(|(id, _)| PlayerId::try_from(id).expect("player count should fit in u8"))
}

pub fn robbery_candidates<'a>(
    rob_hex: Hex,
    robber_id: PlayerId,
    builds: &'a BoardBuildData,
    players: &'a PlayerDataContainer,
) -> impl Iterator<Item = PlayerId> + use<'a> {
    builds
        .query()
        .builds_on_hex(rob_hex)
        .into_iter()
        .filter(move |(id, builds)| {
            *id != robber_id
                && !builds.establishments.is_empty()
                && !players.get(*id).resources().is_empty()
        })
        .map(|(id, _)| id)
}

pub fn resource_distribution_for_roll(
    state: &GameState,
    start_player: PlayerId,
    num: TileNum,
) -> ResourceDistribution {
    let mut claims = [crate::gameplay::primitives::ResourceSet::EMPTY; 8];
    let hexes = state.board.hexes_by_num(num);
    for player_id in player_order_from(start_player, state.players.count()) {
        for establishment in &state.builds[player_id].establishments {
            let adjacent = establishment.vtx.as_set();
            for hex in hexes.iter().filter(|hex| adjacent.contains(hex)) {
                if *hex == state.board_state.robber_pos {
                    continue;
                }
                if let Tile::Resource { resource, .. } = state.board.arrangement[*hex] {
                    claims[player_id.index()][resource] +=
                        u16::from(establishment.stage.harvest_amount());
                }
            }
        }
    }
    for resource in crate::gameplay::primitives::Resource::iter() {
        let total: u16 = claims.iter().map(|r| r[resource]).sum();
        if total > state.bank.resources[resource] {
            let recipients = claims.iter().filter(|r| r[resource] > 0).count();
            for claim in &mut claims {
                claim[resource] = if recipients == 1 {
                    claim[resource].min(state.bank.resources[resource])
                } else {
                    0
                };
            }
        }
    }
    let mut by_player = ResourceDistribution::new();
    for player_id in player_order_from(start_player, state.players.count()) {
        if !claims[player_id.index()].is_empty() {
            by_player.push((player_id, claims[player_id.index()]));
        }
    }

    by_player
}

pub fn get_ports_acquired(
    ports: &BTreeMap<Intersection, PortKind>,
    builds: &BoardBuildData,
) -> Vec<SmallSet<PortKind, PLAYER_PORTS_INLINE>> {
    let mut result = Vec::new();
    for id in 0..builds.players().len() {
        let mut set = SmallSet::new();

        let player_id = PlayerId::try_from(id).expect("player count should fit in u8");
        for est in builds.by_player(player_id).establishments.iter() {
            if let Some(port) = ports.get(&est.vtx) {
                set.insert(*port);
            }
        }
        result.push(set);
    }

    result
}

pub(crate) fn longest_road_owner(
    current_owner: Option<PlayerId>,
    longest_road_lengths: &[u16],
) -> Option<PlayerId> {
    const MIN_LONGEST_ROAD: u16 = 5;

    if let Some(owner) = current_owner {
        let owner_len = longest_road_lengths[owner.index()];
        if owner_len >= MIN_LONGEST_ROAD
            && longest_road_lengths
                .iter()
                .enumerate()
                .all(|(id, &len)| id == owner.index() || len <= owner_len)
        {
            return Some(owner);
        }
    }

    let best_len = longest_road_lengths.iter().copied().max().unwrap_or(0);
    if best_len < MIN_LONGEST_ROAD {
        return None;
    }

    let mut best_players = longest_road_lengths
        .iter()
        .enumerate()
        .filter(|&(_, &len)| len == best_len)
        .map(|(id, _)| PlayerId::try_from(id).expect("player count should fit in u8"));

    let best = best_players.next()?;
    if best_players.next().is_none() {
        Some(best)
    } else {
        None
    }
}

#[cfg(test)]
mod shortage_tests {
    use super::*;
    use crate::gameplay::{
        field::state::BuildCollection,
        game::state::SetupGameState,
        primitives::{
            Resource, ResourceSet,
            build::{BoardBuildData, Establishment, EstablishmentType},
        },
    };

    fn shortage(single_player: bool) -> (GameState, crate::math::dice::TileNum, Resource) {
        let mut game = SetupGameState::default().finish();
        let (hex, resource, number) = game
            .board
            .arrangement
            .hex_enum_iter()
            .find_map(|(h, t)| match t {
                Tile::Resource { resource, number } => Some((h, resource, number)),
                _ => None,
            })
            .unwrap();
        game.board_state.robber_pos = hex.neighbors()[0];
        let mut builds = (0..4)
            .map(|_| BuildCollection {
                establishments: vec![],
                roads: vec![],
            })
            .collect::<Vec<_>>();
        for (i, vtx) in hex.vertices_arr().into_iter().step_by(3).enumerate() {
            builds[if single_player { 0 } else { i }]
                .establishments
                .push(Establishment {
                    vtx,
                    stage: EstablishmentType::City,
                });
        }
        game.builds = BoardBuildData::from_build_collections(builds);
        game.bank.resources = ResourceSet::EMPTY;
        game.bank.resources[resource] = 3;
        (game, number, resource)
    }

    #[test]
    fn shortage_with_multiple_claimants_withholds_resource_in_any_turn_order() {
        let (game, roll, resource) = shortage(false);
        for start in 0..4 {
            let payouts = resource_distribution_for_roll(&game, PlayerId::new(start), roll);
            assert!(payouts.iter().all(|(_, r)| r[resource] == 0));
        }
    }

    #[test]
    fn sole_claimant_receives_remaining_cards_even_when_cities_request_more() {
        let (game, roll, resource) = shortage(true);
        let payouts = resource_distribution_for_roll(&game, PlayerId::new(0), roll);
        assert_eq!(payouts.iter().map(|(_, r)| r[resource]).sum::<u16>(), 3);
    }
}
