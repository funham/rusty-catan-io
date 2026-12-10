#[cfg(domestic_trading = "FULL")]
use crate::gameplay::{
    game::trade::{TradeOfferId, TradeResponseState, TradeSession, TradeSessionId},
    primitives::trade::PlayerTrade,
};

use crate::gameplay::{
    constants::costs,
    game::{
        decision::{DecisionId, OpenDecision},
        engine::lifecycle::{EngineState, FinishedEngine, PlayingEngine, SetupEngine},
        event::GameEvent,
        index::GameIndex,
        run::GameResult,
    },
    primitives::{
        build::{Build, Establishment, EstablishmentType, Road},
        dev_card::{DevCardKind, DevCardUsage, UsableDevCard},
        player::{PlayerId, player_ids},
        resource::{Resource, ResourceSet},
        trade::BankTrade,
    },
};
use crate::{
    algorithm,
    math::dice::{DiceOutcome, DiceRoll},
    topology::{Hex, Intersection},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineApplyError {
    WrongState,
    InvalidInitialPlacement,
    InvalidResourceTransfer,
    InvalidBuild,
    InvalidDevCardDraw,
    InvalidDevCardUse,
    InvalidTradeSession,
    DomesticTradingDisabled,
}

#[inline]
pub fn apply_event(lifecycle: &mut EngineState, event: &GameEvent) -> Result<(), EngineApplyError> {
    match event {
        #[cfg(domestic_trading = "OFF")]
        GameEvent::DecisionOpened(decision) if decision.is_domestic_trade() => {
            Err(EngineApplyError::DomesticTradingDisabled)
        }
        GameEvent::GameEnded { result } => finish(lifecycle, result),
        GameEvent::GameStarted => game_started(lifecycle),
        GameEvent::CommandRejected {
            counts_toward_limit,
            ..
        } => command_rejected(lifecycle, *counts_toward_limit),
        GameEvent::InitialSettlementBuilt { .. }
        | GameEvent::InitialRoadBuilt { .. }
        | GameEvent::InitialPlacementBuilt { .. }
        | GameEvent::InitialResourcesGranted { .. }
        | GameEvent::TurnStarted { .. } => apply_setup_or_playing(lifecycle, event),
        _ => apply_current_phase(lifecycle, event),
    }
}

#[inline]
fn command_rejected(
    lifecycle: &mut EngineState,
    counts_toward_limit: bool,
) -> Result<(), EngineApplyError> {
    if counts_toward_limit {
        match lifecycle {
            EngineState::Setup(active) => {
                active.invalid_actions += 1;
            }
            EngineState::Playing(active) => {
                active.invalid_actions += 1;
            }
            _ => {}
        }
    }
    Ok(())
}

#[inline]
fn apply_current_phase(
    lifecycle: &mut EngineState,
    event: &GameEvent,
) -> Result<(), EngineApplyError> {
    match lifecycle {
        EngineState::Setup(setup) => apply_setup(setup, event),
        EngineState::Playing(active) => apply_playing(active, event),
        _ => Err(EngineApplyError::WrongState),
    }
}

#[inline]
fn game_started(lifecycle: &mut EngineState) -> Result<(), EngineApplyError> {
    let EngineState::Unstarted(unstarted) = lifecycle else {
        return Err(EngineApplyError::WrongState);
    };
    let setup = unstarted.as_ref().clone().into_setup();
    *lifecycle = EngineState::Setup(Box::new(setup));
    Ok(())
}

#[inline]
fn apply_setup_or_playing(
    lifecycle: &mut EngineState,
    event: &GameEvent,
) -> Result<(), EngineApplyError> {
    match lifecycle {
        EngineState::Setup(setup) => {
            apply_setup(setup, event)?;
            if let GameEvent::TurnStarted { player_id, .. } = event {
                let mut active = setup.as_ref().clone().into_playing();
                turn_started(&mut active, *player_id);
                *lifecycle = EngineState::Playing(Box::new(active));
            }
            Ok(())
        }
        EngineState::Playing(active) => apply_playing(active, event),
        _ => Err(EngineApplyError::WrongState),
    }
}

#[inline]
fn apply_playing(active: &mut PlayingEngine, event: &GameEvent) -> Result<(), EngineApplyError> {
    match event {
        GameEvent::GameStarted => return Err(EngineApplyError::WrongState),
        GameEvent::DecisionOpened(decision) => decision_opened(active, decision),
        GameEvent::DecisionClosed { decision_id } => decision_closed(active, *decision_id),
        GameEvent::CommandRejected { .. } => {}
        GameEvent::InitialSettlementBuilt { .. } | GameEvent::InitialRoadBuilt { .. } => {
            return Err(EngineApplyError::WrongState);
        }
        GameEvent::InitialPlacementBuilt {
            player_id,
            settlement,
            road,
        } => initial_placement_built(active, *player_id, *settlement, *road)?,
        GameEvent::InitialResourcesGranted {
            player_id,
            resources,
        } => initial_resources_granted(active, *player_id, *resources)?,
        GameEvent::ResourcesDistributed { by_player } => resources_distributed(active, by_player),
        GameEvent::DiceRolled { player_id, value } => dice_rolled(active, *player_id, *value),
        GameEvent::ResourceStolen {
            player_id,
            robbed_id,
            resource,
        } => resource_stolen(active, *player_id, *robbed_id, *resource)?,
        GameEvent::TurnStarted { player_id, .. } => turn_started(active, *player_id),
        GameEvent::TurnEnded { .. } => turn_ended(active),
        GameEvent::Built { player_id, build } => built(active, *player_id, *build)?,
        GameEvent::DevCardBought { player_id } => dev_card_bought(active, *player_id)?,
        GameEvent::DevCardDrawn { player_id, card } => dev_card_drawn(active, *player_id, *card)?,
        GameEvent::DevCardPlayed { player_id, card } => dev_card_played(active, *player_id, *card)?,
        GameEvent::FreeRoadBuilt { player_id, road } => {
            if active.road_building_remaining == 0
                || active.game.turn.get_turn_index() != *player_id
            {
                return Err(EngineApplyError::InvalidDevCardUse);
            }
            active
                .game
                .builds
                .try_build(*player_id, Build::Road(*road))
                .map_err(|_| EngineApplyError::InvalidBuild)?;
            active.road_building_remaining -= 1;
            active
                .index
                .refresh_after_build(&active.game, *player_id, Build::Road(*road));
        }
        GameEvent::DevCardUsed { player_id, usage } => dev_card_used(active, *player_id, usage)?,
        GameEvent::BankTradeCompleted { player_id, trade } => {
            bank_trade_completed(active, *player_id, *trade)?
        }
        #[cfg(domestic_trading = "FULL")]
        GameEvent::TradeOpened {
            session_id,
            proposer_id,
            offer,
            ..
        } => trade_opened(active, *session_id, *proposer_id, *offer)?,
        #[cfg(domestic_trading = "FULL")]
        GameEvent::TradeOfferAdded {
            session_id,
            player_id,
            offer_id,
            offer,
        } => trade_offer_added(active, *session_id, *player_id, *offer_id, *offer)?,
        #[cfg(domestic_trading = "FULL")]
        GameEvent::TradeResponseUpdated {
            session_id,
            player_id,
            response,
        } => trade_response_updated(active, *session_id, *player_id, *response)?,
        #[cfg(domestic_trading = "FULL")]
        GameEvent::TradeCompleted {
            session_id,
            proposer_id,
            peer_id,
            offer_id,
            offer_proposer_id,
            trade,
        } => trade_completed(
            active,
            *session_id,
            *proposer_id,
            *peer_id,
            *offer_id,
            *offer_proposer_id,
            *trade,
        )?,
        #[cfg(domestic_trading = "FULL")]
        GameEvent::TradeCancelled { session_id, .. } => trade_cancelled(active, *session_id)?,
        #[cfg(domestic_trading = "OFF")]
        GameEvent::TradeOpened { .. }
        | GameEvent::TradeOfferAdded { .. }
        | GameEvent::TradeResponseUpdated { .. }
        | GameEvent::TradeCompleted { .. }
        | GameEvent::TradeCancelled { .. } => {
            return Err(EngineApplyError::DomesticTradingDisabled);
        }
        GameEvent::PlayerDiscarded {
            player_id,
            resources,
        } => player_discarded(active, *player_id, *resources)?,
        GameEvent::RobberMoved { hex, .. } => robber_moved(active, *hex),
        GameEvent::GameEnded { .. } => {}
    }
    Ok(())
}

#[inline]
fn decision_opened(active: &mut PlayingEngine, decision: &OpenDecision) {
    active.next_decision_id = active.next_decision_id.max(decision.id.0 + 1);
    active.pending.push(decision.clone());
}

#[inline]
fn decision_closed(active: &mut PlayingEngine, decision_id: DecisionId) {
    active.pending.close(decision_id);
}

#[inline]
fn apply_setup(active: &mut SetupEngine, event: &GameEvent) -> Result<(), EngineApplyError> {
    match event {
        GameEvent::DecisionOpened(decision) => setup_decision_opened(active, decision),
        GameEvent::DecisionClosed { decision_id } => {
            active.pending.close(*decision_id);
        }
        GameEvent::InitialSettlementBuilt {
            player_id,
            settlement,
        } => {
            if active.initial_settlement.is_some()
                || active.setup_turn.get_turn_index() != *player_id
                || !active
                    .table
                    .board
                    .arrangement
                    .intersections()
                    .into_iter()
                    .any(|v| v == *settlement)
            {
                return Err(EngineApplyError::InvalidInitialPlacement);
            }
            active
                .table
                .builds
                .try_init_settlement(*player_id, *settlement)
                .map_err(|_| EngineApplyError::InvalidInitialPlacement)?;
            active.initial_settlement = Some((*player_id, *settlement));
            active.index = GameIndex::rebuild_table(&active.table);
        }
        GameEvent::InitialRoadBuilt { player_id, road } => {
            let Some((owner, settlement)) = active.initial_settlement else {
                return Err(EngineApplyError::InvalidInitialPlacement);
            };
            if owner != *player_id || !active.table.board.paths().contains(&road.path) {
                return Err(EngineApplyError::InvalidInitialPlacement);
            }
            active
                .table
                .builds
                .try_init_road(*player_id, settlement, *road)
                .map_err(|_| EngineApplyError::InvalidInitialPlacement)?;
            active.initial_settlement = None;
            active.setup_turn.next();
            active.index = GameIndex::rebuild_table(&active.table);
        }
        GameEvent::InitialPlacementBuilt {
            player_id,
            settlement,
            road,
        } => setup_initial_placement_built(active, *player_id, *settlement, *road)?,
        GameEvent::InitialResourcesGranted {
            player_id,
            resources,
        } => setup_initial_resources_granted(active, *player_id, *resources)?,
        GameEvent::TurnStarted { .. } => {}
        _ => return Err(EngineApplyError::WrongState),
    }
    Ok(())
}

#[inline]
fn setup_decision_opened(active: &mut SetupEngine, decision: &OpenDecision) {
    active.next_decision_id = active.next_decision_id.max(decision.id.0 + 1);
    active.pending.push(decision.clone());
}

#[inline]
fn setup_initial_placement_built(
    active: &mut SetupEngine,
    player_id: PlayerId,
    settlement: Intersection,
    road: Road,
) -> Result<(), EngineApplyError> {
    active
        .table
        .builds
        .try_init_place(
            player_id,
            road,
            Establishment {
                vtx: settlement,
                stage: EstablishmentType::Settlement,
            },
        )
        .map_err(|_| EngineApplyError::InvalidInitialPlacement)?;
    active.setup_turn.next();
    active.index = GameIndex::rebuild_table(&active.table);
    Ok(())
}

#[inline]
fn setup_initial_resources_granted(
    active: &mut SetupEngine,
    player_id: PlayerId,
    resources: ResourceSet,
) -> Result<(), EngineApplyError> {
    active
        .table
        .transfer_from_bank(resources, player_id)
        .map_err(|_| EngineApplyError::InvalidResourceTransfer)
}

#[inline]
fn initial_placement_built(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    settlement: Intersection,
    road: Road,
) -> Result<(), EngineApplyError> {
    active
        .game
        .builds
        .try_init_place(
            player_id,
            road,
            Establishment {
                vtx: settlement,
                stage: EstablishmentType::Settlement,
            },
        )
        .map_err(|_| EngineApplyError::InvalidInitialPlacement)?;
    active.index = GameIndex::rebuild(&active.game);
    Ok(())
}

#[inline]
fn initial_resources_granted(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    resources: ResourceSet,
) -> Result<(), EngineApplyError> {
    active
        .game
        .transfer_from_bank(resources, player_id)
        .map_err(|_| EngineApplyError::InvalidResourceTransfer)
}

#[inline]
fn resources_distributed(active: &mut PlayingEngine, by_player: &[(PlayerId, ResourceSet)]) {
    for (player_id, resources) in by_player {
        let _ = active.game.transfer_from_bank(*resources, *player_id);
    }
}

#[inline]
fn dice_rolled(active: &mut PlayingEngine, player_id: PlayerId, value: DiceRoll) {
    if matches!(value.resolve(), DiceOutcome::Seven) {
        active.pending_discards =
            algorithm::player_order_from(player_id, active.game.players.count())
                .filter(|pid| active.game.players.get(*pid).resources().total() > 7)
                .collect();
    }
}

#[inline]
fn resource_stolen(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    robbed_id: PlayerId,
    resource: Resource,
) -> Result<(), EngineApplyError> {
    active
        .game
        .players_resource_transfer(robbed_id, player_id, resource.into())
        .map_err(|_| EngineApplyError::InvalidResourceTransfer)
}

#[inline]
fn turn_started(active: &mut PlayingEngine, player_id: PlayerId) {
    active.dev_card_used_this_turn = false;
    active.road_building_remaining = 0;
    active
        .game
        .players
        .get_mut(player_id)
        .dev_cards_reset_queue();
}

#[inline]
fn turn_ended(active: &mut PlayingEngine) {
    active.game.turn.next();
}

#[inline]
fn built(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    build: Build,
) -> Result<(), EngineApplyError> {
    active
        .game
        .build(player_id, build)
        .map_err(|_| EngineApplyError::InvalidBuild)?;
    active
        .index
        .refresh_after_build(&active.game, player_id, build);
    Ok(())
}

#[inline]
fn dev_card_bought(
    active: &mut PlayingEngine,
    player_id: PlayerId,
) -> Result<(), EngineApplyError> {
    active
        .game
        .transfer_to_bank(costs::DEV_CARD, player_id)
        .map_err(|_| EngineApplyError::InvalidResourceTransfer)?;
    Ok(())
}

#[inline]
fn dev_card_drawn(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    card: DevCardKind,
) -> Result<(), EngineApplyError> {
    let drawn = active
        .game
        .bank
        .draw_dev_card()
        .ok_or(EngineApplyError::InvalidDevCardDraw)?;
    if drawn != card {
        return Err(EngineApplyError::InvalidDevCardDraw);
    }
    active.game.players.get_mut(player_id).dev_cards_add(card);
    Ok(())
}

#[inline]
fn dev_card_played(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    card: UsableDevCard,
) -> Result<(), EngineApplyError> {
    if active.dev_card_used_this_turn {
        return Err(EngineApplyError::InvalidDevCardUse);
    }
    active
        .game
        .players
        .get_mut(player_id)
        .dev_cards_move_to_used(card)
        .map_err(|_| EngineApplyError::InvalidDevCardUse)?;
    active.dev_card_used_this_turn = true;
    active.road_building_remaining = if card == UsableDevCard::RoadBuild {
        2
    } else {
        0
    };
    active.index.largest_army_owner = active.game.players.best_army();
    Ok(())
}

fn dev_card_used(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    usage: &DevCardUsage,
) -> Result<(), EngineApplyError> {
    dev_card_played(active, player_id, usage.card_kind())?;
    apply_dev_card_usage(active, player_id, usage)?;
    active
        .index
        .refresh_after_dev_card(&active.game, player_id, usage);
    active.road_building_remaining = 0;
    Ok(())
}

#[inline]
fn apply_dev_card_usage(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    usage: &DevCardUsage,
) -> Result<(), EngineApplyError> {
    match usage {
        DevCardUsage::Knight { .. } => Ok(()),
        DevCardUsage::YearOfPlentyOne(resource) => active
            .game
            .transfer_from_bank((*resource).into(), player_id)
            .map_err(|_| EngineApplyError::InvalidResourceTransfer),
        DevCardUsage::YearOfPlenty(resources) => {
            for resource in resources {
                active
                    .game
                    .transfer_from_bank((*resource).into(), player_id)
                    .map_err(|_| EngineApplyError::InvalidResourceTransfer)?;
            }
            Ok(())
        }
        DevCardUsage::RoadBuild(paths) => {
            for path in paths {
                active
                    .game
                    .builds
                    .try_build(player_id, Build::Road(Road { path: *path }))
                    .map_err(|_| EngineApplyError::InvalidBuild)?;
            }
            Ok(())
        }
        DevCardUsage::RoadBuildOne(path) => {
            active
                .game
                .builds
                .try_build(player_id, Build::Road(Road { path: *path }))
                .map_err(|_| EngineApplyError::InvalidBuild)?;
            Ok(())
        }
        DevCardUsage::RoadBuildSkip => Ok(()),
        DevCardUsage::Monopoly(resource) => {
            for other_id in player_ids(active.game.players.count()) {
                if other_id == player_id {
                    continue;
                }
                let resources = (
                    *resource,
                    active.game.players.get(other_id).resources()[*resource],
                )
                    .into();
                active
                    .game
                    .players_resource_transfer(other_id, player_id, resources)
                    .map_err(|_| EngineApplyError::InvalidResourceTransfer)?;
            }
            Ok(())
        }
    }
}

#[inline]
fn bank_trade_completed(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    trade: BankTrade,
) -> Result<(), EngineApplyError> {
    active
        .game
        .trade_with_bank(player_id, trade)
        .map_err(|_| EngineApplyError::InvalidResourceTransfer)?;
    Ok(())
}

#[inline]
#[cfg(domestic_trading = "FULL")]
fn trade_opened(
    active: &mut PlayingEngine,
    session_id: TradeSessionId,
    proposer_id: PlayerId,
    offer: PlayerTrade,
) -> Result<(), EngineApplyError> {
    if active.trade_sessions.len() != session_id.0 as usize {
        return Err(EngineApplyError::InvalidTradeSession);
    }
    active.trade_sessions.push(TradeSession::new(
        session_id,
        proposer_id,
        offer,
        active.game.players.count(),
    ));
    Ok(())
}

#[inline]
#[cfg(domestic_trading = "FULL")]
fn trade_offer_added(
    active: &mut PlayingEngine,
    session_id: TradeSessionId,
    player_id: PlayerId,
    offer_id: TradeOfferId,
    offer: PlayerTrade,
) -> Result<(), EngineApplyError> {
    let session = active
        .trade_sessions
        .get_mut(session_id.0 as usize)
        .ok_or(EngineApplyError::InvalidTradeSession)?;
    let added = session.add_counter_offer(player_id, offer);
    if added != offer_id {
        return Err(EngineApplyError::InvalidTradeSession);
    }
    Ok(())
}

#[inline]
#[cfg(domestic_trading = "FULL")]
fn trade_response_updated(
    active: &mut PlayingEngine,
    session_id: TradeSessionId,
    player_id: PlayerId,
    response: TradeResponseState,
) -> Result<(), EngineApplyError> {
    let session = active
        .trade_sessions
        .get_mut(session_id.0 as usize)
        .ok_or(EngineApplyError::InvalidTradeSession)?;
    session.set_response(player_id, response);
    Ok(())
}

#[inline]
#[cfg(domestic_trading = "FULL")]
fn trade_completed(
    active: &mut PlayingEngine,
    session_id: TradeSessionId,
    proposer_id: PlayerId,
    peer_id: PlayerId,
    offer_id: TradeOfferId,
    offer_proposer_id: PlayerId,
    trade: PlayerTrade,
) -> Result<(), EngineApplyError> {
    let (proposer_resources, peer_resources) = {
        let session = active
            .trade_sessions
            .get_mut(session_id.0 as usize)
            .ok_or(EngineApplyError::InvalidTradeSession)?;
        let offer = session
            .offer(offer_id)
            .ok_or(EngineApplyError::InvalidTradeSession)?;
        if offer.proposer != offer_proposer_id || offer.trade != trade {
            return Err(EngineApplyError::InvalidTradeSession);
        }
        let resources = if offer_proposer_id == proposer_id {
            (trade.give, trade.take)
        } else {
            (trade.take, trade.give)
        };
        session.open = false;
        resources
    };
    active
        .game
        .players_resource_exchange((proposer_id, proposer_resources), (peer_id, peer_resources))
        .map_err(|_| EngineApplyError::InvalidResourceTransfer)?;
    Ok(())
}

#[inline]
#[cfg(domestic_trading = "FULL")]
fn trade_cancelled(
    active: &mut PlayingEngine,
    session_id: TradeSessionId,
) -> Result<(), EngineApplyError> {
    let session = active
        .trade_sessions
        .get_mut(session_id.0 as usize)
        .ok_or(EngineApplyError::InvalidTradeSession)?;
    session.open = false;
    Ok(())
}

#[inline]
fn player_discarded(
    active: &mut PlayingEngine,
    player_id: PlayerId,
    resources: ResourceSet,
) -> Result<(), EngineApplyError> {
    active
        .game
        .transfer_to_bank(resources, player_id)
        .map_err(|_| EngineApplyError::InvalidResourceTransfer)?;
    if let Some(index) = active.pending_discards.iter().position(|p| *p == player_id) {
        active.pending_discards.remove(index);
    }
    Ok(())
}

#[inline]
fn robber_moved(active: &mut PlayingEngine, hex: Hex) {
    active.game.board_state.robber_pos = hex;
}

fn finish(lifecycle: &mut EngineState, result: &GameResult) -> Result<(), EngineApplyError> {
    let active = match lifecycle {
        EngineState::Playing(active) => active.as_ref().clone(),
        EngineState::Setup(setup) => setup.as_ref().clone().into_playing(),
        _ => return Err(EngineApplyError::WrongState),
    };
    *lifecycle = EngineState::Finished(Box::new(FinishedEngine {
        game: active.game,
        index: active.index,
        result: result.clone(),
    }));
    Ok(())
}
