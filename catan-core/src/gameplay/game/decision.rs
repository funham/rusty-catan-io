use serde::{Deserialize, Serialize};
use smallvec::SmallVec;

use crate::{gameplay::primitives::player::PlayerId, topology::Hex};

use super::trade::TradeSessionId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DecisionId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenDecision {
    pub id: DecisionId,
    pub player_id: PlayerId,
    pub kind: DecisionKind,
    pub lifetime: DecisionLifetime,
}

impl OpenDecision {
    pub fn id(&self) -> DecisionId {
        self.id
    }

    pub fn player_id(&self) -> PlayerId {
        self.player_id
    }

    pub fn kind(&self) -> DecisionKind {
        self.kind
    }

    #[cfg(domestic_trading = "OFF")]
    pub(crate) fn is_domestic_trade(&self) -> bool {
        matches!(
            self.kind,
            DecisionKind::TradeResponse { .. } | DecisionKind::TradeOwnerAction { .. }
        ) || matches!(self.lifetime, DecisionLifetime::UntilSessionClosed(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionLifetime {
    OneShot,
    UntilSessionClosed(TradeSessionId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecisionKind {
    InitialPlacement, // legacy compound snapshots
    InitialSettlement,
    InitialRoad {
        settlement: crate::topology::Intersection,
    },
    InitCommand,
    PostDiceCommand,
    PostDevCardCommand,
    RegularCommand,
    MoveRobber,
    ChooseRobbedPlayer {
        robber_pos: Hex,
    },
    DiscardHalf {
        required: u16,
    },
    TradeResponse {
        session: TradeSessionId,
    },
    TradeOwnerAction {
        session: TradeSessionId,
    },
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DecisionAllocator {
    next: u64,
}

impl DecisionAllocator {
    pub(crate) fn new(next: u64) -> Self {
        Self { next }
    }

    pub(crate) fn open(
        &mut self,
        player_id: PlayerId,
        kind: DecisionKind,
        lifetime: DecisionLifetime,
    ) -> OpenDecision {
        let decision = OpenDecision {
            id: DecisionId(self.next),
            player_id,
            kind,
            lifetime,
        };
        self.next += 1;
        decision
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PendingDecisions {
    #[cfg_attr(
        domestic_trading = "OFF",
        serde(deserialize_with = "without_domestic_trade")
    )]
    decisions: SmallVec<[OpenDecision; 64]>,
}

impl PendingDecisions {
    pub fn get(&self, id: DecisionId) -> Option<&OpenDecision> {
        self.decisions.iter().find(|decision| decision.id == id)
    }

    pub fn push(&mut self, decision: OpenDecision) {
        self.decisions.push(decision);
    }

    pub fn iter(&self) -> impl Iterator<Item = &OpenDecision> {
        self.decisions.iter()
    }

    pub fn close(&mut self, id: DecisionId) -> Option<OpenDecision> {
        let index = self
            .decisions
            .iter()
            .position(|decision| decision.id == id)?;
        Some(self.decisions.remove(index))
    }

    pub fn close_session(&mut self, session: TradeSessionId) -> Vec<OpenDecision> {
        let mut closed = Vec::new();
        let mut index = 0;
        while index < self.decisions.len() {
            if self.decisions[index].lifetime == DecisionLifetime::UntilSessionClosed(session) {
                closed.push(self.decisions.remove(index));
            } else {
                index += 1;
            }
        }
        closed
    }

    pub fn close_all(&mut self) -> impl IntoIterator<Item = OpenDecision> {
        std::mem::take(&mut self.decisions)
    }
}

#[cfg(domestic_trading = "OFF")]
fn without_domestic_trade<'de, D>(deserializer: D) -> Result<SmallVec<[OpenDecision; 64]>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let decisions = SmallVec::<[OpenDecision; 64]>::deserialize(deserializer)?;
    if decisions.iter().any(OpenDecision::is_domestic_trade) {
        return Err(serde::de::Error::custom(
            "snapshot has a pending domestic trade",
        ));
    }
    Ok(decisions)
}
