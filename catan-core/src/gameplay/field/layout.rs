use rand::{Rng, seq::SliceRandom};
use serde::{Deserialize, Serialize};
use smallvec::{SmallVec, smallvec};

use super::{BoardArrangement, BoardArrangementError, BoardTiles, PortMap, PortPos};
use crate::{
    constants::field::{
        DEFAULT_FIELD_SIZE, DEFAULT_PORT_COUNT, INWARD_SPIRAL_INDICES, MAX_INLINE_FIELD_SIZE,
        MAX_INLINE_PORT_COUNT, NUM_TILES_DEFAULT_ARRANGEMENT,
    },
    gameplay::primitives::{PortKind, Tile, resource::Resource},
    math::dice::TileNum,
    topology::{Hex, HexIndex, SignedAxis},
};

pub(crate) const BASE_FIELD_SIZE: usize = DEFAULT_FIELD_SIZE;
pub(crate) const NUMBER_TOKEN_COUNT: usize = BASE_FIELD_SIZE - 1;
pub(crate) const RED_NUMBER_COUNT: usize = 4;
const DEFAULT_DESERT_SETUP_INDEX: usize = 11;

pub(crate) type TileLayer = BoardTiles;
pub(crate) type TerrainLayer = SmallVec<[TerrainTile; MAX_INLINE_FIELD_SIZE]>;
pub(crate) type NumberLayer = SmallVec<[TileNum; NUMBER_TOKEN_COUNT]>;
pub(crate) type PortKindLayer = SmallVec<[PortKind; MAX_INLINE_PORT_COUNT]>;
type SetupIndices = SmallVec<[usize; NUMBER_TOKEN_COUNT]>;
type RedSlots = SmallVec<[usize; RED_NUMBER_COUNT]>;
type RedHexes = SmallVec<[Hex; RED_NUMBER_COUNT]>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum TerrainTile {
    Desert,
    Resource { resource: Resource },
}

pub(crate) const DEFAULT_PORT_POSITIONS: [PortPos; DEFAULT_PORT_COUNT] = [
    PortPos {
        hex: Hex { q: 0, r: 3 },
        orient: SignedAxis::QP,
    },
    PortPos {
        hex: Hex { q: -2, r: 3 },
        orient: SignedAxis::SP,
    },
    PortPos {
        hex: Hex { q: -3, r: 2 },
        orient: SignedAxis::SP,
    },
    PortPos {
        hex: Hex { q: -3, r: 0 },
        orient: SignedAxis::RP,
    },
    PortPos {
        hex: Hex { q: -1, r: -2 },
        orient: SignedAxis::QN,
    },
    PortPos {
        hex: Hex { q: 1, r: -3 },
        orient: SignedAxis::QN,
    },
    PortPos {
        hex: Hex { q: 3, r: -3 },
        orient: SignedAxis::SN,
    },
    PortPos {
        hex: Hex { q: 3, r: -1 },
        orient: SignedAxis::RN,
    },
    PortPos {
        hex: Hex { q: 2, r: 1 },
        orient: SignedAxis::RN,
    },
];

pub(crate) const DEFAULT_PORT_KINDS: [PortKind; DEFAULT_PORT_COUNT] = [
    PortKind::Universal,
    PortKind::Special(Resource::Wheat),
    PortKind::Special(Resource::Ore),
    PortKind::Universal,
    PortKind::Special(Resource::Sheep),
    PortKind::Universal,
    PortKind::Universal,
    PortKind::Special(Resource::Brick),
    PortKind::Special(Resource::Wood),
];

const OLD_ENGINE_TERRAIN: [TerrainTile; BASE_FIELD_SIZE] = [
    TerrainTile::Desert,
    TerrainTile::Resource {
        resource: Resource::Brick,
    },
    TerrainTile::Resource {
        resource: Resource::Wood,
    },
    TerrainTile::Resource {
        resource: Resource::Sheep,
    },
    TerrainTile::Resource {
        resource: Resource::Wheat,
    },
    TerrainTile::Resource {
        resource: Resource::Ore,
    },
    TerrainTile::Resource {
        resource: Resource::Wood,
    },
    TerrainTile::Resource {
        resource: Resource::Sheep,
    },
    TerrainTile::Resource {
        resource: Resource::Brick,
    },
    TerrainTile::Resource {
        resource: Resource::Wheat,
    },
    TerrainTile::Resource {
        resource: Resource::Ore,
    },
    TerrainTile::Resource {
        resource: Resource::Wood,
    },
    TerrainTile::Resource {
        resource: Resource::Sheep,
    },
    TerrainTile::Resource {
        resource: Resource::Brick,
    },
    TerrainTile::Resource {
        resource: Resource::Wheat,
    },
    TerrainTile::Resource {
        resource: Resource::Ore,
    },
    TerrainTile::Resource {
        resource: Resource::Wood,
    },
    TerrainTile::Resource {
        resource: Resource::Sheep,
    },
    TerrainTile::Resource {
        resource: Resource::Wheat,
    },
];

pub(crate) fn default_terrain_layer() -> TerrainLayer {
    let mut terrain = smallvec![TerrainTile::Desert; BASE_FIELD_SIZE];
    for (engine_index, tile) in OLD_ENGINE_TERRAIN.into_iter().enumerate() {
        terrain[INWARD_SPIRAL_INDICES[engine_index]] = tile;
    }
    let current_desert = terrain
        .iter()
        .position(|tile| matches!(tile, TerrainTile::Desert))
        .expect("default terrain should contain a desert");
    terrain.swap(current_desert, DEFAULT_DESERT_SETUP_INDEX);
    terrain
}

pub(crate) fn default_number_layer() -> NumberLayer {
    NUM_TILES_DEFAULT_ARRANGEMENT.into_iter().collect()
}

pub(crate) fn default_port_kinds() -> PortKindLayer {
    DEFAULT_PORT_KINDS.into_iter().collect()
}

pub(crate) fn ports_from_kinds(kinds: &PortKindLayer) -> Result<PortMap, BoardArrangementError> {
    if kinds.len() != DEFAULT_PORT_COUNT {
        return Err(BoardArrangementError::WrongPortLayerSize {
            expected: DEFAULT_PORT_COUNT,
            actual: kinds.len(),
        });
    }

    Ok(DEFAULT_PORT_POSITIONS
        .into_iter()
        .zip(kinds.iter().copied())
        .collect())
}

pub(crate) fn materialize_tiles(
    terrain: &TerrainLayer,
    numbers: &NumberLayer,
) -> Result<TileLayer, BoardArrangementError> {
    if terrain.len() != BASE_FIELD_SIZE {
        return Err(BoardArrangementError::WrongTerrainLayerSize {
            expected: BASE_FIELD_SIZE,
            actual: terrain.len(),
        });
    }
    if numbers.len() != NUMBER_TOKEN_COUNT {
        return Err(BoardArrangementError::WrongNumberLayerSize {
            expected: NUMBER_TOKEN_COUNT,
            actual: numbers.len(),
        });
    }

    let desert_count = terrain
        .iter()
        .filter(|tile| matches!(tile, TerrainTile::Desert))
        .count();
    match desert_count {
        0 => return Err(BoardArrangementError::MissingDesert),
        1 => {}
        actual => {
            return Err(BoardArrangementError::InvalidDesertCount {
                expected: 1,
                actual,
            });
        }
    }

    let desert_setup_index = terrain
        .iter()
        .position(|tile| matches!(tile, TerrainTile::Desert))
        .ok_or(BoardArrangementError::MissingDesert)?;
    let mut tiles = smallvec![Tile::Desert; BASE_FIELD_SIZE];

    for engine_index in 0..BASE_FIELD_SIZE {
        let setup_index = INWARD_SPIRAL_INDICES[engine_index];
        tiles[engine_index] = match terrain[setup_index] {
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
    }

    Ok(tiles)
}

pub(crate) fn try_standard_arrangement() -> Result<BoardArrangement, BoardArrangementError> {
    let terrain = default_terrain_layer();
    let numbers = default_number_layer();
    let tiles = materialize_tiles(&terrain, &numbers)?;
    let ports = ports_from_kinds(&default_port_kinds())?;
    validate_no_adjacent_red_numbers(&tiles)?;
    BoardArrangement::try_build(2, tiles, ports)
}

pub fn standard_arrangement() -> BoardArrangement {
    try_standard_arrangement().expect("typed default arrangement should be valid")
}

pub fn random_arrangement<R>(rng: &mut R) -> Result<BoardArrangement, BoardArrangementError>
where
    R: Rng + ?Sized,
{
    let mut terrain = default_terrain_layer();
    terrain.as_mut_slice().shuffle(rng);
    let numbers = random_number_layer(&terrain, rng)?;
    let port_kinds = random_port_kinds(rng);
    let tiles = materialize_tiles(&terrain, &numbers)?;
    validate_no_adjacent_red_numbers(&tiles)?;
    BoardArrangement::try_build(2, tiles, ports_from_kinds(&port_kinds)?)
}

pub(crate) fn is_red_number(number: TileNum) -> bool {
    matches!(number.get(), 6 | 8)
}

pub(crate) fn has_adjacent_red_numbers(tiles: &BoardTiles) -> bool {
    let mut reds = RedHexes::new();

    for (index, tile) in tiles.iter().copied().enumerate() {
        let (Tile::Resource { number, .. } | Tile::River { number }) = tile else {
            continue;
        };
        if !is_red_number(number) {
            continue;
        }

        let hex = HexIndex::spiral_to_hex(index);
        if reds.iter().any(|other| {
            hex.neighbors()
                .into_iter()
                .any(|neighbor| neighbor == *other)
        }) {
            return true;
        }
        reds.push(hex);
    }

    false
}

pub(crate) fn validate_no_adjacent_red_numbers(
    tiles: &BoardTiles,
) -> Result<(), BoardArrangementError> {
    if has_adjacent_red_numbers(tiles) {
        return Err(BoardArrangementError::AdjacentRedNumbers);
    }

    Ok(())
}

pub(crate) fn random_number_layer<R>(
    terrain: &TerrainLayer,
    rng: &mut R,
) -> Result<NumberLayer, BoardArrangementError>
where
    R: Rng + ?Sized,
{
    let desert_count = terrain
        .iter()
        .filter(|tile| matches!(tile, TerrainTile::Desert))
        .count();
    if desert_count != 1 {
        return Err(if desert_count == 0 {
            BoardArrangementError::MissingDesert
        } else {
            BoardArrangementError::InvalidDesertCount {
                expected: 1,
                actual: desert_count,
            }
        });
    }

    let mut resource_slots = SetupIndices::new();
    for (setup_index, tile) in terrain.iter().enumerate() {
        if matches!(tile, TerrainTile::Resource { .. }) {
            resource_slots.push(setup_index);
        }
    }

    let mut reds = NumberLayer::new();
    let mut non_reds = NumberLayer::new();
    for number in default_number_layer() {
        if is_red_number(number) {
            reds.push(number);
        } else {
            non_reds.push(number);
        }
    }
    reds.as_mut_slice().shuffle(rng);
    non_reds.as_mut_slice().shuffle(rng);

    let red_slots = choose_red_slots(&resource_slots, rng)?;
    let desert_setup_index = terrain
        .iter()
        .position(|tile| matches!(tile, TerrainTile::Desert))
        .ok_or(BoardArrangementError::MissingDesert)?;
    let mut placed = [None; NUMBER_TOKEN_COUNT];
    let mut red_iter = reds.into_iter();

    for setup_index in red_slots {
        let number_index = number_index_for_setup(setup_index, desert_setup_index);
        placed[number_index] = red_iter.next();
    }

    let mut non_red_iter = non_reds.into_iter();
    for setup_index in resource_slots {
        let number_index = number_index_for_setup(setup_index, desert_setup_index);
        if placed[number_index].is_none() {
            placed[number_index] = non_red_iter.next();
        }
    }

    Ok(placed
        .into_iter()
        .map(|number| number.expect("every number slot should be filled"))
        .collect())
}

fn choose_red_slots<R>(
    resource_slots: &SetupIndices,
    rng: &mut R,
) -> Result<RedSlots, BoardArrangementError>
where
    R: Rng + ?Sized,
{
    let mut candidates = resource_slots.clone();
    candidates.as_mut_slice().shuffle(rng);

    let mut chosen = RedSlots::new();
    if pick_red_slot(&candidates, 0, &mut chosen) {
        return Ok(chosen);
    }

    Err(BoardArrangementError::CannotPlaceRedNumbers)
}

fn pick_red_slot(candidates: &[usize], start: usize, chosen: &mut RedSlots) -> bool {
    if chosen.len() == RED_NUMBER_COUNT {
        return true;
    }
    if candidates.len().saturating_sub(start) + chosen.len() < RED_NUMBER_COUNT {
        return false;
    }

    for index in start..candidates.len() {
        let candidate = candidates[index];
        if chosen
            .iter()
            .all(|existing| !setup_indices_adjacent(candidate, *existing))
        {
            chosen.push(candidate);
            if pick_red_slot(candidates, index + 1, chosen) {
                return true;
            }
            chosen.pop();
        }
    }

    false
}

fn setup_indices_adjacent(left: usize, right: usize) -> bool {
    let left_hex = HexIndex::spiral_to_hex(engine_index_for_setup(left));
    let right_hex = HexIndex::spiral_to_hex(engine_index_for_setup(right));
    left_hex.distance(&right_hex) == 1
}

fn engine_index_for_setup(setup_index: usize) -> usize {
    INWARD_SPIRAL_INDICES
        .iter()
        .position(|index| *index == setup_index)
        .expect("setup index should exist in inward spiral mapping")
}

fn number_index_for_setup(setup_index: usize, desert_setup_index: usize) -> usize {
    if setup_index < desert_setup_index {
        setup_index
    } else {
        setup_index - 1
    }
}

pub(crate) fn random_port_kinds<R>(rng: &mut R) -> PortKindLayer
where
    R: Rng + ?Sized,
{
    let mut kinds = default_port_kinds();
    kinds.as_mut_slice().shuffle(rng);
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::SmallRng};
    use std::collections::BTreeMap;

    use crate::tile_num;

    #[test]
    fn default_terrain_has_19_tiles_and_one_desert() {
        let terrain = default_terrain_layer();

        assert_eq!(terrain.len(), BASE_FIELD_SIZE);
        assert_eq!(
            terrain
                .iter()
                .filter(|tile| matches!(tile, TerrainTile::Desert))
                .count(),
            1
        );
    }

    #[test]
    fn default_numbers_have_18_tokens_and_no_seven() {
        let numbers = default_number_layer();

        assert_eq!(numbers.len(), NUMBER_TOKEN_COUNT);
        assert!(numbers.iter().all(|number| number.get() != 7));
    }

    #[test]
    fn default_ports_have_fixed_positions() {
        let ports = ports_from_kinds(&default_port_kinds()).unwrap();

        assert_eq!(ports.len(), DEFAULT_PORT_COUNT);
        assert!(
            DEFAULT_PORT_POSITIONS
                .into_iter()
                .all(|position| ports.contains_key(&position))
        );
    }

    #[test]
    fn materialize_skips_number_token_for_desert() {
        let terrain = smallvec![
            TerrainTile::Resource {
                resource: Resource::Brick
            },
            TerrainTile::Desert,
            TerrainTile::Resource {
                resource: Resource::Wood
            },
            TerrainTile::Resource {
                resource: Resource::Sheep
            },
            TerrainTile::Resource {
                resource: Resource::Wheat
            },
            TerrainTile::Resource {
                resource: Resource::Ore
            },
            TerrainTile::Resource {
                resource: Resource::Brick
            },
            TerrainTile::Resource {
                resource: Resource::Wood
            },
            TerrainTile::Resource {
                resource: Resource::Sheep
            },
            TerrainTile::Resource {
                resource: Resource::Wheat
            },
            TerrainTile::Resource {
                resource: Resource::Ore
            },
            TerrainTile::Resource {
                resource: Resource::Brick
            },
            TerrainTile::Resource {
                resource: Resource::Wood
            },
            TerrainTile::Resource {
                resource: Resource::Sheep
            },
            TerrainTile::Resource {
                resource: Resource::Wheat
            },
            TerrainTile::Resource {
                resource: Resource::Ore
            },
            TerrainTile::Resource {
                resource: Resource::Brick
            },
            TerrainTile::Resource {
                resource: Resource::Wood
            },
            TerrainTile::Resource {
                resource: Resource::Sheep
            },
        ];
        let numbers = default_number_layer();

        let tiles = materialize_tiles(&terrain, &numbers).unwrap();
        let engine_index = engine_index_for_setup(2);

        assert!(matches!(
            tiles[engine_index],
            Tile::Resource {
                number,
                ..
            } if number == numbers[1]
        ));
    }

    #[test]
    fn materialize_uses_inward_spiral_mapping() {
        let terrain = default_terrain_layer();
        let numbers = default_number_layer();

        let tiles = materialize_tiles(&terrain, &numbers).unwrap();

        for (engine_index, tile) in tiles.into_iter().enumerate() {
            let setup_index = INWARD_SPIRAL_INDICES[engine_index];
            assert_eq!(
                matches!(tile, Tile::Desert),
                terrain[setup_index] == TerrainTile::Desert
            );
        }
    }

    #[test]
    fn standard_arrangement_has_expected_tile_count() {
        assert_eq!(standard_arrangement().len(), BASE_FIELD_SIZE);
    }

    #[test]
    fn standard_arrangement_has_no_resource_without_number() {
        let resource_count = standard_arrangement()
            .iter()
            .filter(|tile| matches!(tile, Tile::Resource { .. } | Tile::River { .. }))
            .count();

        assert_eq!(resource_count, NUMBER_TOKEN_COUNT);
    }

    #[test]
    fn red_number_validator_rejects_adjacent_six_and_eight() {
        let tiles = adjacent_red_tiles(tile_num!(6), tile_num!(8));

        assert!(matches!(
            validate_no_adjacent_red_numbers(&tiles),
            Err(BoardArrangementError::AdjacentRedNumbers)
        ));
    }

    #[test]
    fn red_number_validator_rejects_adjacent_six_and_six() {
        let tiles = adjacent_red_tiles(tile_num!(6), tile_num!(6));

        assert!(matches!(
            validate_no_adjacent_red_numbers(&tiles),
            Err(BoardArrangementError::AdjacentRedNumbers)
        ));
    }

    #[test]
    fn red_number_validator_accepts_standard_arrangement() {
        let arrangement = standard_arrangement();
        let tiles = arrangement.iter().collect();

        assert!(validate_no_adjacent_red_numbers(&tiles).is_ok());
    }

    #[test]
    fn random_arrangement_preserves_resource_counts() {
        let mut rng = SmallRng::seed_from_u64(1);

        let arrangement = random_arrangement(&mut rng).unwrap();

        assert_eq!(
            resource_counts(standard_arrangement().iter()),
            resource_counts(arrangement.iter())
        );
    }

    #[test]
    fn random_arrangement_preserves_number_counts() {
        let mut rng = SmallRng::seed_from_u64(2);

        let arrangement = random_arrangement(&mut rng).unwrap();

        assert_eq!(
            number_counts(standard_arrangement().iter()),
            number_counts(arrangement.iter())
        );
    }

    #[test]
    fn random_arrangement_preserves_port_positions() {
        let mut rng = SmallRng::seed_from_u64(3);

        let arrangement = random_arrangement(&mut rng).unwrap();

        assert!(
            DEFAULT_PORT_POSITIONS
                .into_iter()
                .all(|position| arrangement.ports().contains_key(&position))
        );
    }

    #[test]
    fn random_arrangement_shuffles_port_kinds_with_seed() {
        let mut rng = SmallRng::seed_from_u64(4);

        let arrangement = random_arrangement(&mut rng).unwrap();
        let kinds = arrangement
            .ports()
            .values()
            .copied()
            .collect::<PortKindLayer>();

        assert_ne!(kinds, default_port_kinds());
    }

    #[test]
    fn random_arrangement_never_has_adjacent_red_numbers_for_many_seeds() {
        for seed in 0..256 {
            let mut rng = SmallRng::seed_from_u64(seed);
            let arrangement = random_arrangement(&mut rng).unwrap();
            let tiles = arrangement.iter().collect();

            assert!(!has_adjacent_red_numbers(&tiles), "seed {seed}");
        }
    }

    fn adjacent_red_tiles(left: TileNum, right: TileNum) -> BoardTiles {
        let mut tiles = smallvec![Tile::Desert; BASE_FIELD_SIZE];
        tiles[0] = Tile::Resource {
            resource: Resource::Brick,
            number: left,
        };
        tiles[1] = Tile::Resource {
            resource: Resource::Wood,
            number: right,
        };
        tiles
    }

    fn resource_counts(tiles: impl Iterator<Item = Tile>) -> BTreeMap<Resource, usize> {
        let mut counts = BTreeMap::new();
        for tile in tiles {
            if let Tile::Resource { resource, .. } = tile {
                *counts.entry(resource).or_default() += 1;
            }
        }
        counts
    }

    fn number_counts(tiles: impl Iterator<Item = Tile>) -> BTreeMap<TileNum, usize> {
        let mut counts = BTreeMap::new();
        for tile in tiles {
            if let Tile::Resource { number, .. } | Tile::River { number } = tile {
                *counts.entry(number).or_default() += 1;
            }
        }
        counts
    }
}
