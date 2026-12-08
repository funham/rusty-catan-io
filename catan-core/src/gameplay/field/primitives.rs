use std::{
    collections::BTreeMap,
    fmt,
    ops::{Index, IndexMut},
};

use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use crate::{
    common::SmallSet,
    constants,
    gameplay::primitives::{PortKind, Tile},
    math::dice::{DiceRoll, TileNum},
    topology::{Hex, HexIndex, Intersection, Path, SignedAxis},
};

pub type PortMap = BTreeMap<PortPos, PortKind>;
pub(crate) const BOARD_TILES_INLINE: usize = constants::field::MAX_INLINE_FIELD_SIZE;
pub(crate) type BoardTiles = SmallVec<[Tile; BOARD_TILES_INLINE]>;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct PortPos {
    pub hex: Hex,
    pub orient: SignedAxis,
}

impl PortPos {
    pub fn intersections(&self) -> [Intersection; 2] {
        self.path().intersections()
    }

    pub fn path(&self) -> Path {
        Path::try_from((self.hex, self.hex + self.orient.dir())).unwrap()
    }
}

#[derive(Debug, Clone)]
pub struct BoardArrangement {
    field_radius: u8,
    tiles: BoardTiles,
    port_map: PortMap,
}

#[derive(Debug)]
pub enum BoardArrangementError {
    InconsistentSizes(String),
    MissingDesert,
    WrongTerrainLayerSize { expected: usize, actual: usize },
    WrongNumberLayerSize { expected: usize, actual: usize },
    WrongPortLayerSize { expected: usize, actual: usize },
    InvalidDesertCount { expected: usize, actual: usize },
    AdjacentRedNumbers,
    CannotPlaceRedNumbers,
    UnsupportedPortPosition(PortPos),
}

impl fmt::Display for BoardArrangementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

impl BoardArrangement {
    pub fn try_build(
        field_radius: u8,
        tiles: BoardTiles,
        ports_info: PortMap,
    ) -> Result<Self, BoardArrangementError> {
        if HexIndex::spiral_start_of_ring(field_radius as usize + 1) != tiles.len() {
            return Err(BoardArrangementError::InconsistentSizes("".to_string()));
        }

        Ok(Self {
            field_radius,
            tiles,
            port_map: ports_info,
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = Tile> {
        self.tiles.iter().copied()
    }

    pub fn enum_iter(&self) -> impl Iterator<Item = (usize, Tile)> {
        self.tiles.iter().copied().enumerate()
    }

    pub fn hex_iter(&self) -> impl Iterator<Item = Hex> {
        (0..self.tiles.len()).map(HexIndex::spiral_to_hex)
    }

    pub fn hex_iter_with_ocean(&self) -> impl Iterator<Item = Hex> {
        (0..HexIndex::spiral_start_of_ring(4)).map(HexIndex::spiral_to_hex)
    }

    pub fn hex_enum_iter(&self) -> impl Iterator<Item = (Hex, Tile)> {
        self.hex_iter().zip(self.tiles.iter().copied())
    }

    pub fn intersections(&self) -> impl IntoIterator<Item = Intersection> {
        self.hex_enum_iter()
            .flat_map(|(hex, _)| hex.vertices_arr())
            .collect::<SmallSet<_, 64>>()
    }

    pub fn path_set(&self) -> SmallSet<Path, 72> {
        self.hex_iter()
            .flat_map(|h| h.paths_arr())
            .collect::<SmallSet<_, 72>>()
    }

    pub fn radius(&self) -> u8 {
        self.field_radius
    }

    pub fn paths(&self) -> impl IntoIterator<Item = Path> {
        self.path_set()
    }

    pub fn ports(&self) -> &PortMap {
        &self.port_map
    }

    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
}

impl Index<usize> for BoardArrangement {
    type Output = Tile;

    fn index(&self, index: usize) -> &Self::Output {
        &self.tiles[index]
    }
}

impl Index<Hex> for BoardArrangement {
    type Output = Tile;

    fn index(&self, index: Hex) -> &Self::Output {
        &self[index.index().to_spiral()]
    }
}

#[derive(Debug, Clone, Default)]
pub struct HexesByNum {
    arr: [SmallSet<Hex, 4>; 10],
}

impl Index<TileNum> for HexesByNum {
    type Output = SmallSet<Hex, 4>;

    fn index(&self, index: TileNum) -> &Self::Output {
        let num: u8 = index.into();
        let min = DiceRoll::MIN_VALUE;
        let index = num - min;
        &self.arr[if num < 7 {
            index as usize
        } else {
            index as usize - 1
        }]
    }
}

impl IndexMut<TileNum> for HexesByNum {
    fn index_mut(&mut self, index: TileNum) -> &mut Self::Output {
        let num: u8 = index.into();
        let min = DiceRoll::MIN_VALUE;
        let index = num - min;
        &mut self.arr[if num < 7 {
            index as usize
        } else {
            index as usize - 1
        }]
    }
}
