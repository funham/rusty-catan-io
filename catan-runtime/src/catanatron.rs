//! Stable base-board and action mapping for the pinned Catanatron JAX fork.
//! See `docs/catanatron.md` for the upstream revision and sequencing contract.
use catan_core::{
    gameplay::primitives::{
        dev_card::{DevCardKind, DevCardUsage, UsableDevCard},
        resource::Resource,
    },
    topology::{Hex, Intersection, Path},
};
use serde::{Deserialize, Serialize};

pub const UPSTREAM_REVISION: &str = "42315bfbd5446b0b6472bd55ca07c5b5ee6bdca7";
pub const RESOURCES: [Resource; 5] = [
    Resource::Wood,
    Resource::Brick,
    Resource::Sheep,
    Resource::Wheat,
    Resource::Ore,
];
pub const DEV_CARDS: [DevCardKind; 5] = [
    DevCardKind::Usable(UsableDevCard::Knight),
    DevCardKind::Usable(UsableDevCard::YearOfPlenty),
    DevCardKind::Usable(UsableDevCard::Monopoly),
    DevCardKind::Usable(UsableDevCard::RoadBuild),
    DevCardKind::VictoryPoint,
];
const TILE_COORDS: [(i32, i32); 19] = [
    (0, 0),
    (1, 0),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (0, -1),
    (1, -1),
    (2, 0),
    (1, 1),
    (0, 2),
    (-1, 2),
    (-2, 2),
    (-2, 1),
    (-2, 0),
    (-1, -1),
    (0, -2),
    (1, -2),
    (2, -2),
    (2, -1),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MappingError(pub &'static str);
impl std::fmt::Display for MappingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}
impl std::error::Error for MappingError {}
type Result<T> = std::result::Result<T, MappingError>;

pub fn resource_id(resource: Resource) -> usize {
    RESOURCES.iter().position(|&r| r == resource).unwrap()
}
pub fn resource(id: usize) -> Result<Resource> {
    RESOURCES
        .get(id)
        .copied()
        .ok_or(MappingError("resource ID outside 0..5"))
}
pub fn dev_card_id(card: DevCardKind) -> usize {
    DEV_CARDS.iter().position(|&c| c == card).unwrap()
}
pub fn dev_card(id: usize) -> Result<DevCardKind> {
    DEV_CARDS
        .get(id)
        .copied()
        .ok_or(MappingError("development card ID outside 0..5"))
}
pub fn cube(hex: Hex) -> [i32; 3] {
    [hex.q, -hex.q - hex.r, hex.r]
}
pub fn axial(cube: [i32; 3]) -> Result<Hex> {
    if cube.iter().map(|&x| i64::from(x)).sum::<i64>() != 0 {
        return Err(MappingError("invalid cube coordinate"));
    }
    Ok(Hex::new(cube[0], cube[2]))
}

/// Canonical BASE topology; custom boards must use a separate mapping.
#[derive(Debug, Clone)]
pub struct Topology {
    tiles: Vec<Hex>,
    nodes: Vec<Intersection>,
    edges: Vec<(usize, usize)>,
}
impl Default for Topology {
    fn default() -> Self {
        Self::base()
    }
}
impl Topology {
    pub fn base() -> Self {
        let tiles: Vec<_> = TILE_COORDS
            .into_iter()
            .map(|(q, r)| Hex::new(q, r))
            .collect();
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        for tile in &tiles {
            let vertices = tile.vertices_arr();
            // Upstream NodeRef order: N, NE, SE, S, SW, NW.
            let ids: Vec<_> = [1, 0, 5, 4, 3, 2]
                .into_iter()
                .map(|i| {
                    let vertex = vertices[i];
                    if let Some(id) = nodes.iter().position(|&v| v == vertex) {
                        id
                    } else {
                        nodes.push(vertex);
                        nodes.len() - 1
                    }
                })
                .collect();
            for i in 0..6 {
                let (a, b) = (ids[i], ids[(i + 1) % 6]);
                edges.push((a.min(b), a.max(b)));
            }
        }
        edges.sort_unstable();
        edges.dedup();
        Self {
            tiles,
            nodes,
            edges,
        }
    }
    pub fn tile(&self, id: usize) -> Result<Hex> {
        self.tiles
            .get(id)
            .copied()
            .ok_or(MappingError("invalid base tile ID"))
    }
    pub fn tile_id(&self, hex: Hex) -> Result<usize> {
        self.tiles
            .iter()
            .position(|&h| h == hex)
            .ok_or(MappingError("hex outside base board"))
    }
    pub fn node(&self, id: usize) -> Result<Intersection> {
        self.nodes
            .get(id)
            .copied()
            .ok_or(MappingError("invalid base node ID"))
    }
    pub fn node_id(&self, node: Intersection) -> Result<usize> {
        self.nodes
            .iter()
            .position(|&v| v == node)
            .ok_or(MappingError("node outside base board"))
    }
    pub fn edge_nodes(&self, id: usize) -> Result<(usize, usize)> {
        self.edges
            .get(id)
            .copied()
            .ok_or(MappingError("invalid base edge ID"))
    }
    pub fn edge(&self, id: usize) -> Result<Path> {
        let (a, b) = self.edge_nodes(id)?;
        Path::try_from((self.node(a)?, self.node(b)?))
            .map_err(|_| MappingError("invalid edge endpoints"))
    }
    pub fn edge_id(&self, path: Path) -> Result<usize> {
        let [a, b] = path.intersections();
        let (a, b) = (self.node_id(a)?, self.node_id(b)?);
        self.edges
            .binary_search(&(a.min(b), a.max(b)))
            .map_err(|_| MappingError("edge outside base board"))
    }

    pub fn build_action(
        &self,
        build: catan_core::gameplay::primitives::build::Build,
    ) -> Result<Action> {
        use catan_core::gameplay::primitives::build::{Build, EstablishmentType};
        match build {
            Build::Road(road) => Ok(Action::BuildRoad(self.edge_id(road.path)?)),
            Build::Establishment(piece) => {
                let id = self.node_id(piece.vtx)?;
                Ok(match piece.stage {
                    EstablishmentType::Settlement => Action::BuildSettlement(id),
                    EstablishmentType::City => Action::BuildCity(id),
                })
            }
        }
    }
    pub fn build(&self, action: &Action) -> Result<catan_core::gameplay::primitives::build::Build> {
        use catan_core::gameplay::primitives::build::{
            Build, Establishment, EstablishmentType, Road,
        };
        match action {
            Action::BuildRoad(id) => Ok(Build::Road(Road {
                path: self.edge(*id)?,
            })),
            Action::BuildSettlement(id) | Action::BuildCity(id) => {
                Ok(Build::Establishment(Establishment {
                    vtx: self.node(*id)?,
                    stage: if matches!(action, Action::BuildCity(_)) {
                        EstablishmentType::City
                    } else {
                        EstablishmentType::Settlement
                    },
                }))
            }
            _ => Err(MappingError("action is not a build")),
        }
    }
    /// A native discard bundle expands to individual upstream selections.
    pub fn discard_plan(
        resources: &catan_core::gameplay::primitives::resource::ResourceSet,
    ) -> Vec<Action> {
        RESOURCES
            .into_iter()
            .flat_map(|r| std::iter::repeat_n(Action::Discard(r), resources[r] as usize))
            .collect()
    }
    pub fn discard_bundle(
        plan: &[Action],
    ) -> Result<catan_core::gameplay::primitives::resource::ResourceSet> {
        let mut resources = catan_core::gameplay::primitives::resource::ResourceSet::EMPTY;
        for action in plan {
            let Action::Discard(r) = action else {
                return Err(MappingError("non-discard action in discard plan"));
            };
            resources[*r] = resources[*r]
                .checked_add(1)
                .ok_or(MappingError("discard bundle overflow"))?;
        }
        Ok(resources)
    }
    /// Select the actual port rate from host-generated legal options, never infer
    /// it from a JAX action ID (which contains only the two resource types).
    pub fn bank_trade(
        action: &Action,
        legal: &[catan_core::gameplay::primitives::trade::BankTrade],
    ) -> Result<catan_core::gameplay::primitives::trade::BankTrade> {
        let Action::MaritimeTrade { give, take } = action else {
            return Err(MappingError("action is not a maritime trade"));
        };
        legal
            .iter()
            .filter(|t| t.give == *give && t.take == *take)
            .min_by_key(|t| t.to_bank().total())
            .copied()
            .ok_or(MappingError("maritime trade is not legal"))
    }

    /// Convert a complete native card choice to the upstream sequence of actions.
    /// Callers must validate the plan in the engine before applying upstream actions.
    pub fn dev_plan(
        &self,
        usage: DevCardUsage,
        actor: usize,
        players: usize,
    ) -> Result<Vec<Action>> {
        check_seats(actor, players)?;
        Ok(match usage {
            DevCardUsage::YearOfPlenty(pair) => vec![Action::YearOfPlenty(pair.to_vec())],
            DevCardUsage::YearOfPlentyOne(r) => vec![Action::YearOfPlenty(vec![r])],
            DevCardUsage::Monopoly(r) => vec![Action::Monopoly(r)],
            DevCardUsage::RoadBuild(paths) => vec![
                Action::PlayRoadBuilding,
                Action::BuildRoad(self.edge_id(paths[0])?),
                Action::BuildRoad(self.edge_id(paths[1])?),
            ],
            DevCardUsage::RoadBuildOne(path) => vec![
                Action::PlayRoadBuilding,
                Action::BuildRoad(self.edge_id(path)?),
            ],
            DevCardUsage::RoadBuildSkip => vec![Action::PlayRoadBuilding],
            DevCardUsage::Knight { rob_hex, robbed_id } => {
                let victim = robbed_id.map(|p| usize::from(p.get()));
                if victim.is_some_and(|p| p >= players || p == actor) {
                    return Err(MappingError("invalid robber victim"));
                }
                vec![
                    Action::PlayKnight,
                    Action::MoveRobber {
                        tile: self.tile_id(rob_hex)?,
                        victim_offset: victim.map_or(0, |p| (p + players - actor) % players),
                    },
                ]
            }
        })
    }
    /// Inverse of `dev_plan`; rejects incomplete or extra actions.
    pub fn dev_usage(&self, plan: &[Action], actor: usize, players: usize) -> Result<DevCardUsage> {
        check_seats(actor, players)?;
        match plan {
            [Action::YearOfPlenty(v)] => match v.as_slice() {
                [a] => Ok(DevCardUsage::YearOfPlentyOne(*a)),
                [a, b] => Ok(DevCardUsage::YearOfPlenty([*a, *b])),
                _ => Err(MappingError("YOP requires one or two resources")),
            },
            [Action::Monopoly(r)] => Ok(DevCardUsage::Monopoly(*r)),
            [Action::PlayRoadBuilding] => Ok(DevCardUsage::RoadBuildSkip),
            [Action::PlayRoadBuilding, Action::BuildRoad(a)] => {
                Ok(DevCardUsage::RoadBuildOne(self.edge(*a)?))
            }
            [
                Action::PlayRoadBuilding,
                Action::BuildRoad(a),
                Action::BuildRoad(b),
            ] => Ok(DevCardUsage::RoadBuild([self.edge(*a)?, self.edge(*b)?])),
            [
                Action::PlayKnight,
                Action::MoveRobber {
                    tile,
                    victim_offset,
                },
            ] if *victim_offset < players => Ok(DevCardUsage::Knight {
                rob_hex: self.tile(*tile)?,
                robbed_id: if *victim_offset == 0 {
                    None
                } else {
                    Some(catan_core::gameplay::primitives::player::PlayerId::new(
                        ((actor + victim_offset) % players) as u8,
                    ))
                },
            }),
            _ => Err(MappingError(
                "incomplete or unsupported development-card plan",
            )),
        }
    }
}

/// Normalized upstream action values. Build IDs are base-topology IDs; robber
/// victims are relative seat offsets (0 means no victim). No hidden information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Roll,
    EndTurn,
    BuyDevCard,
    PlayKnight,
    PlayRoadBuilding,
    Discard(Resource),
    BuildRoad(usize),
    BuildSettlement(usize),
    BuildCity(usize),
    YearOfPlenty(Vec<Resource>),
    Monopoly(Resource),
    MoveRobber {
        tile: usize,
        victim_offset: usize,
    },
    /// JAX encodes the resource pair; the actual rate comes from the observation.
    MaritimeTrade {
        give: Resource,
        take: Resource,
    },
}
fn check_seats(actor: usize, players: usize) -> Result<()> {
    if !(2..=4).contains(&players) || actor >= players {
        Err(MappingError("invalid player count or seat"))
    } else {
        Ok(())
    }
}
pub fn action_count(players: usize) -> Result<usize> {
    check_seats(0, players)?;
    Ok(235 + 19 * players)
}
impl Action {
    pub fn encode(&self, players: usize) -> Result<usize> {
        check_seats(0, players)?;
        Ok(match self {
            Self::Roll => 0,
            Self::EndTurn => 1,
            Self::BuyDevCard => 2,
            Self::PlayKnight => 3,
            Self::PlayRoadBuilding => 4,
            Self::Discard(r) => 5 + resource_id(*r),
            Self::BuildRoad(i) if *i < 72 => 10 + i,
            Self::BuildSettlement(i) if *i < 54 => 82 + i,
            Self::BuildCity(i) if *i < 54 => 136 + i,
            Self::YearOfPlenty(v) => match v.as_slice() {
                [r] => 205 + resource_id(*r),
                [a, b] => {
                    let (a, b) = (
                        resource_id(*a).min(resource_id(*b)),
                        resource_id(*a).max(resource_id(*b)),
                    );
                    190 + (0..a).map(|i| 5 - i).sum::<usize>() + b - a
                }
                _ => return Err(MappingError("YOP requires one or two resources")),
            },
            Self::Monopoly(r) => 210 + resource_id(*r),
            Self::MoveRobber {
                tile,
                victim_offset,
            } if *tile < 19 && *victim_offset < players => 215 + tile * players + victim_offset,
            Self::MaritimeTrade { give, take } if give != take => {
                let (g, t) = (resource_id(*give), resource_id(*take));
                215 + 19 * players + g * 4 + t - usize::from(t > g)
            }
            _ => return Err(MappingError("invalid action value")),
        })
    }
    pub fn decode(id: usize, players: usize) -> Result<Self> {
        if id >= action_count(players)? {
            return Err(MappingError("action ID out of range"));
        }
        Ok(match id {
            0 => Self::Roll,
            1 => Self::EndTurn,
            2 => Self::BuyDevCard,
            3 => Self::PlayKnight,
            4 => Self::PlayRoadBuilding,
            5..=9 => Self::Discard(resource(id - 5)?),
            10..=81 => Self::BuildRoad(id - 10),
            82..=135 => Self::BuildSettlement(id - 82),
            136..=189 => Self::BuildCity(id - 136),
            190..=204 => {
                let pairs: Vec<_> = (0..5)
                    .flat_map(|i| (i..5).map(move |j| vec![RESOURCES[i], RESOURCES[j]]))
                    .collect();
                Self::YearOfPlenty(pairs[id - 190].clone())
            }
            205..=209 => Self::YearOfPlenty(vec![resource(id - 205)?]),
            210..=214 => Self::Monopoly(resource(id - 210)?),
            i if i < 215 + 19 * players => Self::MoveRobber {
                tile: (i - 215) / players,
                victim_offset: (i - 215) % players,
            },
            i => {
                let n = i - 215 - 19 * players;
                let (g, t) = (n / 4, n % 4);
                Self::MaritimeTrade {
                    give: resource(g)?,
                    take: resource(t + usize::from(t >= g))?,
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn topology_ids_are_total_bijective_and_pinned() {
        let t = Topology::base();
        assert_eq!((t.tiles.len(), t.nodes.len(), t.edges.len()), (19, 54, 72));
        for i in 0..19 {
            assert_eq!(t.tile_id(t.tile(i).unwrap()).unwrap(), i)
        }
        for i in 0..54 {
            assert_eq!(t.node_id(t.node(i).unwrap()).unwrap(), i)
        }
        for i in 0..72 {
            assert_eq!(t.edge_id(t.edge(i).unwrap()).unwrap(), i)
        }
        assert_eq!(t.edge_nodes(0).unwrap(), (0, 1));
        assert_eq!(t.node(0).unwrap(), Hex::new(0, 0).vertices_arr()[1]);
        assert!(t.edge(72).is_err());
    }
    #[test]
    fn all_jax_actions_roundtrip() {
        for p in 2..=4 {
            for i in 0..action_count(p).unwrap() {
                assert_eq!(Action::decode(i, p).unwrap().encode(p).unwrap(), i)
            }
        }
        assert_eq!(action_count(4).unwrap(), 311);
        assert!(Action::decode(311, 4).is_err());
        assert!(action_count(0).is_err());
    }
    #[test]
    fn card_plans_roundtrip() {
        let t = Topology::base();
        for u in [
            DevCardUsage::RoadBuild([t.edge(0).unwrap(), t.edge(1).unwrap()]),
            DevCardUsage::RoadBuildOne(t.edge(2).unwrap()),
            DevCardUsage::RoadBuildSkip,
            DevCardUsage::YearOfPlentyOne(Resource::Ore),
            DevCardUsage::YearOfPlenty([Resource::Wood, Resource::Ore]),
            DevCardUsage::Monopoly(Resource::Brick),
            DevCardUsage::Knight {
                rob_hex: t.tile(4).unwrap(),
                robbed_id: Some(catan_core::gameplay::primitives::player::PlayerId::new(0)),
            },
        ] {
            assert_eq!(t.dev_usage(&t.dev_plan(u, 3, 4).unwrap(), 3, 4).unwrap(), u)
        }
        assert!(t.dev_usage(&[Action::PlayKnight], 0, 4).is_err());
    }
    #[test]
    fn enum_orders_and_coordinates() {
        for i in 0..5 {
            assert_eq!(resource_id(resource(i).unwrap()), i);
            assert_eq!(dev_card_id(dev_card(i).unwrap()), i)
        }
        assert_eq!(resource(0).unwrap(), Resource::Wood);
        assert_eq!(dev_card(4).unwrap(), DevCardKind::VictoryPoint);
        assert_eq!(axial([2, -1, -1]).unwrap(), Hex::new(2, -1));
        assert!(axial([1, 1, 1]).is_err());
    }
}

#[cfg(test)]
mod upstream_regression {
    use super::*;
    #[test]
    fn topology_matches_pinned_upstream_map_generator() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../data/regressions/catanatron_base.json")).unwrap();
        assert_eq!(fixture["upstream"], UPSTREAM_REVISION);
        let topology = Topology::base();
        for tile in 0..19 {
            assert_eq!(
                serde_json::json!(cube(topology.tile(tile).unwrap())),
                fixture["tile_coordinates"][tile]
            );
            let vertices = topology.tile(tile).unwrap().vertices_arr();
            let ids: Vec<_> = [1, 0, 5, 4, 3, 2]
                .into_iter()
                .map(|i| topology.node_id(vertices[i]).unwrap())
                .collect();
            assert_eq!(serde_json::json!(ids), fixture["tile_nodes"][tile]);
        }
        for edge in 0..72 {
            assert_eq!(
                serde_json::json!(topology.edge_nodes(edge).unwrap()),
                fixture["edges"][edge]
            );
        }
    }
    #[test]
    fn build_discard_and_trade_values_preserve_native_meaning() {
        use catan_core::gameplay::primitives::{
            build::{Build, Road},
            resource::ResourceSet,
            trade::{BankTrade, BankTradeKind},
        };
        let t = Topology::base();
        for i in 0..72 {
            let build = Build::Road(Road {
                path: t.edge(i).unwrap(),
            });
            assert_eq!(t.build(&t.build_action(build).unwrap()).unwrap(), build);
        }
        for i in 0..54 {
            for action in [Action::BuildSettlement(i), Action::BuildCity(i)] {
                assert_eq!(t.build_action(t.build(&action).unwrap()).unwrap(), action);
            }
        }
        let bundle = ResourceSet {
            wood: 3,
            ore: 1,
            ..ResourceSet::EMPTY
        };
        assert_eq!(
            Topology::discard_bundle(&Topology::discard_plan(&bundle)).unwrap(),
            bundle
        );
        assert!(Topology::discard_bundle(&[Action::Roll]).is_err());
        let action = Action::MaritimeTrade {
            give: Resource::Wood,
            take: Resource::Ore,
        };
        let legal = [
            BankTrade {
                give: Resource::Wood,
                take: Resource::Ore,
                kind: BankTradeKind::BankGeneric,
            },
            BankTrade {
                give: Resource::Wood,
                take: Resource::Ore,
                kind: BankTradeKind::PortSpecific,
            },
        ];
        assert_eq!(
            Topology::bank_trade(&action, &legal).unwrap().kind,
            BankTradeKind::PortSpecific
        );
        assert!(Topology::bank_trade(&action, &[]).is_err());
    }
}
