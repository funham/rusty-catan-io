use std::{fs::File, io::BufReader};

use serde::{Deserialize, Serialize, ser::Error as _};
use smallvec::SmallVec;

use crate::{
    constants::field::{
        DEFAULT_FIELD_SIZE, DEFAULT_PORT_COUNT, INWARD_SPIRAL_INDICES, MAX_INLINE_PORT_COUNT,
    },
    gameplay::{
        field::{
            BoardArrangement, BoardArrangementError,
            layout::{
                DEFAULT_PORT_POSITIONS, NumberLayer, TerrainLayer, TerrainTile,
                default_number_layer, default_port_kinds, default_terrain_layer, materialize_tiles,
                ports_from_kinds, validate_no_adjacent_red_numbers,
            },
        },
        primitives::{PortKind, Tile, resource::Resource},
    },
};

type PortKindJsonLayer = SmallVec<[PortKindJsonVal; MAX_INLINE_PORT_COUNT]>;

#[derive(Debug, Serialize, Deserialize)]
struct LayoutDocumentJsonVal {
    schema: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<String>,
    radius: u8,
    order: LayoutOrderJsonVal,
    #[serde(skip_serializing_if = "Option::is_none")]
    terrain: Option<TerrainLayer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    numbers: Option<NumberLayer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ports: Option<PortKindJsonLayer>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LayoutOrderJsonVal {
    InwardSpiralV1,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum PortKindJsonVal {
    Universal,
    Special { resource: Resource },
}

impl Serialize for BoardArrangement {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        if self.radius() != 2 {
            return Err(S::Error::custom("unsupported layout radius"));
        }

        let (terrain, numbers) = decompose_tiles(self).map_err(S::Error::custom)?;
        let ports = decompose_ports(self).map_err(S::Error::custom)?;

        LayoutDocumentJsonVal {
            schema: LAYOUT_SCHEMA.to_owned(),
            id: None,
            radius: self.radius(),
            order: LayoutOrderJsonVal::InwardSpiralV1,
            terrain: Some(terrain),
            numbers: Some(numbers),
            ports: Some(ports),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for BoardArrangement {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = LayoutDocumentJsonVal::deserialize(deserializer)?;
        if raw.schema != LAYOUT_SCHEMA {
            return Err(serde::de::Error::custom("unsupported layout schema"));
        }
        if raw.radius != 2 {
            return Err(serde::de::Error::custom("unsupported layout radius"));
        }

        let terrain = raw.terrain.unwrap_or_else(default_terrain_layer);
        let numbers = raw.numbers.unwrap_or_else(default_number_layer);
        let port_kinds = raw
            .ports
            .map(|ports| ports.into_iter().map(PortKind::from).collect())
            .unwrap_or_else(default_port_kinds);

        let tiles = materialize_tiles(&terrain, &numbers)
            .map_err(|err| serde::de::Error::custom(format!("{err:?}")))?;
        validate_no_adjacent_red_numbers(&tiles)
            .map_err(|err| serde::de::Error::custom(format!("{err:?}")))?;
        let ports = ports_from_kinds(&port_kinds)
            .map_err(|err| serde::de::Error::custom(format!("{err:?}")))?;

        BoardArrangement::try_build(raw.radius, tiles, ports)
            .map_err(|err| serde::de::Error::custom(format!("{err:?}")))
    }
}

const LAYOUT_SCHEMA: &str = "rusty-catan.layout.v2";

pub fn arrangement_from_json(path: &std::path::Path) -> Option<BoardArrangement> {
    let file = File::open(path).ok()?;
    let reader = BufReader::new(file);
    serde_json::from_reader(reader).ok()
}

impl From<PortKind> for PortKindJsonVal {
    fn from(value: PortKind) -> Self {
        match value {
            PortKind::Special(resource) => Self::Special { resource },
            PortKind::Universal => Self::Universal,
        }
    }
}

impl From<PortKindJsonVal> for PortKind {
    fn from(value: PortKindJsonVal) -> Self {
        match value {
            PortKindJsonVal::Special { resource } => Self::Special(resource),
            PortKindJsonVal::Universal => Self::Universal,
        }
    }
}

fn decompose_tiles(
    arrangement: &BoardArrangement,
) -> Result<(TerrainLayer, NumberLayer), BoardArrangementError> {
    if arrangement.len() != DEFAULT_FIELD_SIZE {
        return Err(BoardArrangementError::WrongTerrainLayerSize {
            expected: DEFAULT_FIELD_SIZE,
            actual: arrangement.len(),
        });
    }

    let mut terrain = default_terrain_layer();
    let mut number_slots = [None; DEFAULT_FIELD_SIZE - 1];
    let desert_setup_index = arrangement
        .iter()
        .enumerate()
        .find_map(|(engine_index, tile)| {
            matches!(tile, Tile::Desert).then_some(INWARD_SPIRAL_INDICES[engine_index])
        })
        .ok_or(BoardArrangementError::MissingDesert)?;

    for (engine_index, tile) in arrangement.iter().enumerate() {
        let setup_index = INWARD_SPIRAL_INDICES[engine_index];
        match tile {
            Tile::Desert => terrain[setup_index] = TerrainTile::Desert,
            Tile::Resource { resource, number } => {
                terrain[setup_index] = TerrainTile::Resource { resource };
                let number_index = if setup_index < desert_setup_index {
                    setup_index
                } else {
                    setup_index - 1
                };
                number_slots[number_index] = Some(number);
            }
            Tile::River { .. } => {
                return Err(BoardArrangementError::InconsistentSizes(
                    "river tiles cannot be serialized as base board layout".to_owned(),
                ));
            }
        }
    }

    if terrain.len() != DEFAULT_FIELD_SIZE {
        return Err(BoardArrangementError::WrongTerrainLayerSize {
            expected: DEFAULT_FIELD_SIZE,
            actual: terrain.len(),
        });
    }
    let numbers = number_slots
        .into_iter()
        .map(|number| {
            number.ok_or(BoardArrangementError::WrongNumberLayerSize {
                expected: DEFAULT_FIELD_SIZE - 1,
                actual: 0,
            })
        })
        .collect::<Result<NumberLayer, _>>()?;
    if numbers.len() != DEFAULT_FIELD_SIZE - 1 {
        return Err(BoardArrangementError::WrongNumberLayerSize {
            expected: DEFAULT_FIELD_SIZE - 1,
            actual: numbers.len(),
        });
    }

    Ok((terrain, numbers))
}

fn decompose_ports(
    arrangement: &BoardArrangement,
) -> Result<PortKindJsonLayer, BoardArrangementError> {
    for position in arrangement.ports().keys().copied() {
        if !DEFAULT_PORT_POSITIONS.contains(&position) {
            return Err(BoardArrangementError::UnsupportedPortPosition(position));
        }
    }

    DEFAULT_PORT_POSITIONS
        .iter()
        .map(|position| {
            arrangement
                .ports()
                .get(position)
                .copied()
                .map(PortKindJsonVal::from)
                .ok_or(BoardArrangementError::WrongPortLayerSize {
                    expected: DEFAULT_PORT_COUNT,
                    actual: arrangement.ports().len(),
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        gameplay::field::{
            layout::{PortKindLayer, default_port_kinds, standard_arrangement},
            primitives::PortMap,
        },
        topology::{Hex, SignedAxis},
    };

    #[test]
    fn arrangement_deserialization_rejects_seven_tile_number() {
        let json = r#"{
            "schema": "rusty-catan.layout.v2",
            "id": "invalid",
            "radius": 2,
            "order": "inward_spiral_v1",
            "numbers": [5, 2, 6, 3, 8, 10, 9, 7, 11, 4, 8, 10, 9, 4, 5, 6, 3, 11]
        }"#;

        let result = serde_json::from_str::<BoardArrangement>(json);

        assert!(result.is_err());
    }

    #[test]
    fn layout_deserialization_accepts_empty_layers_and_uses_defaults() {
        let json = r#"{
            "schema": "rusty-catan.layout.v2",
            "radius": 2,
            "order": "inward_spiral_v1"
        }"#;

        let arrangement = serde_json::from_str::<BoardArrangement>(json).unwrap();

        assert_eq!(arrangement.len(), DEFAULT_FIELD_SIZE);
        assert_eq!(
            DEFAULT_PORT_POSITIONS
                .iter()
                .map(|position| arrangement.ports()[position])
                .collect::<PortKindLayer>(),
            default_port_kinds()
        );
    }

    #[test]
    fn layout_deserialization_accepts_custom_terrain_only() {
        let mut terrain = default_terrain_layer();
        terrain.swap(0, 1);
        let terrain = terrain_json(terrain.into_iter());
        let json = format!(
            r#"{{
                "schema": "rusty-catan.layout.v2",
                "radius": 2,
                "order": "inward_spiral_v1",
                "terrain": {terrain}
            }}"#
        );

        let arrangement = serde_json::from_str::<BoardArrangement>(&json).unwrap();

        assert_eq!(arrangement.len(), DEFAULT_FIELD_SIZE);
    }

    #[test]
    fn layout_deserialization_accepts_custom_numbers_only() {
        let json = r#"{
            "schema": "rusty-catan.layout.v2",
            "radius": 2,
            "order": "inward_spiral_v1",
            "numbers": [2, 5, 6, 3, 8, 10, 9, 12, 11, 4, 8, 10, 9, 4, 5, 6, 3, 11]
        }"#;

        let arrangement = serde_json::from_str::<BoardArrangement>(json).unwrap();

        assert_eq!(arrangement.len(), DEFAULT_FIELD_SIZE);
    }

    #[test]
    fn layout_deserialization_accepts_custom_ports_only() {
        let json = r#"{
            "schema": "rusty-catan.layout.v2",
            "radius": 2,
            "order": "inward_spiral_v1",
            "ports": [
                { "kind": "special", "resource": "brick" },
                { "kind": "special", "resource": "wood" },
                { "kind": "special", "resource": "wheat" },
                { "kind": "special", "resource": "sheep" },
                { "kind": "special", "resource": "ore" },
                { "kind": "universal" },
                { "kind": "universal" },
                { "kind": "universal" },
                { "kind": "universal" }
            ]
        }"#;

        let arrangement = serde_json::from_str::<BoardArrangement>(json).unwrap();

        assert_eq!(arrangement.ports().len(), DEFAULT_PORT_COUNT);
    }

    #[test]
    fn layout_deserialization_rejects_adjacent_red_numbers() {
        let json = r#"{
            "schema": "rusty-catan.layout.v2",
            "radius": 2,
            "order": "inward_spiral_v1",
            "terrain": [
                { "kind": "resource", "resource": "brick" },
                { "kind": "resource", "resource": "wood" },
                { "kind": "resource", "resource": "sheep" },
                { "kind": "resource", "resource": "wheat" },
                { "kind": "resource", "resource": "ore" },
                { "kind": "resource", "resource": "brick" },
                { "kind": "resource", "resource": "wood" },
                { "kind": "desert" },
                { "kind": "resource", "resource": "sheep" },
                { "kind": "resource", "resource": "wheat" },
                { "kind": "resource", "resource": "ore" },
                { "kind": "resource", "resource": "brick" },
                { "kind": "resource", "resource": "wood" },
                { "kind": "resource", "resource": "sheep" },
                { "kind": "resource", "resource": "wheat" },
                { "kind": "resource", "resource": "ore" },
                { "kind": "resource", "resource": "brick" },
                { "kind": "resource", "resource": "wood" },
                { "kind": "resource", "resource": "sheep" }
            ],
            "numbers": [6, 8, 2, 3, 4, 5, 9, 10, 11, 12, 3, 4, 5, 9, 10, 11, 6, 8]
        }"#;

        let result = serde_json::from_str::<BoardArrangement>(json);

        assert!(result.is_err());
    }

    #[test]
    fn arrangement_serializes_with_layout_schema_v2() {
        let arrangement = standard_arrangement();

        let raw = serde_json::to_string(&arrangement).unwrap();

        assert!(raw.contains("\"schema\":\"rusty-catan.layout.v2\""));
        assert!(raw.contains("\"order\":\"inward_spiral_v1\""));
        assert!(raw.contains("\"terrain\""));
        assert!(raw.contains("\"numbers\""));
        assert!(raw.contains("\"ports\""));
        serde_json::from_str::<BoardArrangement>(&raw).unwrap();
    }

    #[test]
    fn arrangement_serialization_rejects_non_default_port_positions() {
        let arrangement = BoardArrangement::try_build(
            2,
            standard_arrangement().iter().collect(),
            PortMap::from([(
                crate::gameplay::field::PortPos {
                    hex: Hex { q: 99, r: 99 },
                    orient: SignedAxis::QP,
                },
                PortKind::Universal,
            )]),
        )
        .unwrap();

        assert!(serde_json::to_string(&arrangement).is_err());
    }

    fn terrain_json(terrain: impl Iterator<Item = TerrainTile>) -> String {
        serde_json::to_string(&terrain.collect::<TerrainLayer>()).unwrap()
    }
}
