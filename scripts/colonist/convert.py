"""Colonist omniscient histories -> native f869720 GameEvent records.

No gameplay rule repairs are made. UI-only actions and uncompleted trade offers
are omitted; completed trades get a synthetic native session. Compound native
placements/card plays are buffered until their Colonist substeps finish.
"""
import collections
import copy

RES = {1: 'wood', 2: 'brick', 3: 'sheep', 4: 'wheat', 5: 'ore'}
DEV = {11: {'Usable': 'Knight'}, 12: 'VictoryPoint',
       13: {'Usable': 'Monopoly'}, 14: {'Usable': 'RoadBuild'},
       15: {'Usable': 'YearOfPlenty'}}


def resources(cards):
    out = dict.fromkeys(RES.values(), 0)
    for c in cards:
        out[RES[c]] += 1
    return out


def hx(x, y):
    return {'q': x, 'r': y}


def corner(c):
    x, y, z = c['x'], c['y'], c['z']
    return [hx(x, y), hx(x, y-1), hx(x+1, y-1)] if z == 0 else [hx(x, y), hx(x, y+1), hx(x-1, y+1)]


def edge(c):
    x, y, z = c['x'], c['y'], c['z']
    dx, dy = [(0, -1), (-1, 0), (-1, 1)][z]
    return [hx(x, y), hx(x+dx, y+dy)]


def merge(dst, patch):
    for k, v in patch.items():
        if isinstance(v, dict):
            merge(dst.setdefault(k, {}), v)
        elif v is None:
            dst.pop(k, None)
        else:
            dst[k] = copy.deepcopy(v)


def eligible(d):
    s = d['gameSettings']
    return (len(d['playOrder']) == 4
            and all(s.get(k, 0) == 0 for k in ['modeSetting', 'extensionSetting', 'scenarioSetting', 'mapSetting'])
            and not s.get('friendlyRobber') and s.get('cardDiscardLimit') == 7
            and s.get('victoryPointsToWin') == 10)


def convert(d):
    h = d['eventHistory']
    state = copy.deepcopy(h['initialState'])
    m = state['mapState']
    order = d['playOrder']
    pid = {c: i for i, c in enumerate(order)}
    if state['currentState']['currentTurnPlayerColor'] != order[0]:
        raise ValueError('initial player does not match playOrder')
    steps = []
    pending_settlement = {}
    pending_settlement_index = {}
    dev_pending = None
    session = 0
    setup_pairs = 0
    playing = False
    draws = []
    error = None

    def ev(name, **kwargs):
        return {name: kwargs}

    for idx, raw in enumerate(h['events']):
        patch = raw.get('stateChange', {})
        logs = list(patch.get('gameLogState', {}).values())
        # JSON object insertion order in the source is chronological; sort IDs
        # explicitly rather than depending on that property.
        logs = [v for k, v in sorted(patch.get('gameLogState', {}).items(), key=lambda kv: int(kv[0]))]
        native = []
        try:
            for log in logs:
                t = log['text']; typ = t['type']
                c = t.get('playerColor', log.get('from'))
                p = pid.get(c)
                if typ in (4, 5):
                    piece = t['pieceEnum']
                    section = 'tileEdgeStates' if piece == 0 else 'tileCornerStates'
                    changes = patch.get('mapState', {}).get(section, {})
                    candidates = [(k, v) for k, v in changes.items() if v.get('owner', m[section][k].get('owner')) == c]
                    if len(candidates) != 1:
                        raise ValueError(f'ambiguous build coordinates: {candidates}')
                    k, v = candidates[0]
                    if piece == 0:
                        path = edge(m[section][k])
                        if typ == 4 and not playing:
                            pos = pending_settlement.pop(c)
                            pending_settlement_index.pop(c)
                            native.append(ev('InitialPlacementBuilt', player_id=p, settlement=pos, road={'path': path}))
                            setup_pairs += 1
                            if setup_pairs == 8:
                                native.append(ev('TurnStarted', player_id=0, turn_no=0)); playing = True
                        elif typ == 4:
                            native.append(ev('FreeRoadBuilt', player_id=p, road={'path':path}))
                        elif typ == 5:
                            native.append(ev('Built', player_id=p, build={'Road': {'path': path}}))
                        else:
                            raise ValueError('free road without pending RoadBuild')
                    elif piece in (2, 3):
                        pos = corner(m[section][k])
                        if typ == 4 and not playing:
                            pending_settlement[c] = pos
                            pending_settlement_index[c] = idx
                        else:
                            native.append(ev('Built', player_id=p, build={'Establishment': {
                                'vtx': pos, 'stage': 'Settlement' if piece == 2 else 'City'}}))
                    else:
                        raise ValueError(f'unsupported piece {piece}')
                elif typ == 47:
                    r = resources(t['cardsToBroadcast'])
                    if t['distributionType'] == 0:
                        native.append(ev('InitialResourcesGranted', player_id=p, resources=r))
                    elif t['distributionType'] == 1:
                        # One distribution event per source step, added below.
                        pass
                    else:
                        raise ValueError(f"unsupported distribution {t['distributionType']}")
                elif typ == 10:
                    native.append(ev('DiceRolled', player_id=p, value=t['firstDice']+t['secondDice']))
                elif typ == 11:
                    tile = m['tileHexStates'][str(patch['mechanicRobberState']['locationTileIndex'])]
                    pos = hx(tile['x'], tile['y'])
                    native.append(ev('RobberMoved', player_id=p, hex=pos, robbed_id=None))
                elif typ == 14:
                    if len(t['cardEnums']) != 1: raise ValueError('non-single steal')
                    native.append(ev('ResourceStolen', player_id=pid[log['from']], robbed_id=p, resource=RES[t['cardEnums'][0]]))
                elif typ == 55 and t.get('areResourceCards'):
                    native.append(ev('PlayerDiscarded', player_id=p, resources=resources(t['cardEnums'])))
                elif typ == 1:
                    dp = patch['mechanicDevelopmentCardsState']['players'][str(c)]
                    card = dp['developmentCardsBoughtThisTurn'][-1]
                    draws.append(card)
                    native.extend([ev('DevCardBought', player_id=p), ev('DevCardDrawn', player_id=p, card=DEV[card])])
                elif typ == 20:
                    if dev_pending: raise ValueError('unfinished preceding dev card')
                    if t['cardEnum'] in (11,14):
                        native.append(ev('DevCardPlayed',player_id=p,card=DEV[t['cardEnum']]['Usable']))
                    else:
                        dev_pending = {'card': t['cardEnum'], 'player': p, 'paths': []}
                elif typ == 21:
                    if not dev_pending or dev_pending['card'] != 15: raise ValueError('YOP without play')
                    cards = t['cardEnums']
                    if len(cards) != 2: raise ValueError(f'YOP requires {len(cards)} resources; native API requires two')
                    native.append(ev('DevCardUsed', player_id=p, usage={'YearOfPlenty': [RES[v] for v in cards]})); dev_pending = None
                elif typ == 86:
                    if not dev_pending or dev_pending['card'] != 13: raise ValueError('monopoly without play')
                    native.append(ev('DevCardUsed', player_id=p, usage={'Monopoly': RES[t['cardEnum']]})); dev_pending = None
                elif typ == 116:
                    give, take = t['givenCardEnums'], t['receivedCardEnums']
                    offered = collections.Counter(give)
                    ratios = state['playerStates'][str(c)]['bankTradeRatiosState']
                    units = []
                    for resource, count in sorted(offered.items()):
                        ratio = ratios[str(resource)]
                        if count % ratio: raise ValueError('bank offer is not divisible by port ratio')
                        units.extend([(resource,ratio)] * (count//ratio))
                    if len(units) != len(take): raise ValueError('bank trade unit count mismatch')
                    for (g,ratio),r in zip(units,take):
                        kind = {4:'BankGeneric', 3:'PortGeneric', 2:'PortSpecific'}[ratio]
                        native.append(ev('BankTradeCompleted', player_id=p, trade={'give': RES[g], 'take': RES[r], 'kind': kind}))
                elif typ == 115:
                    trade = {'give': resources(t['givenCardEnums']), 'take': resources(t['receivedCardEnums'])}
                    native.extend([ev('TradeOpened', session_id=session, proposer_id=p, offer_id=0, offer=trade),
                                   ev('TradeCompleted', session_id=session, proposer_id=p, peer_id=pid[t['acceptingPlayerColor']], offer_id=0, offer_proposer_id=p, trade=trade)])
                    session += 1
                # Other logs are UI, connection, offers, or redundant messages.
            distribution = [[pid[l['text']['playerColor']], resources(l['text']['cardsToBroadcast'])]
                            for l in logs if l['text']['type'] == 47 and l['text']['distributionType'] == 1]
            if any(l['text']['type'] == 10 and l['text']['firstDice']+l['text']['secondDice'] != 7 for l in logs):
                native.append(ev('ResourcesDistributed', by_player=distribution))
            old = state['currentState']
            cur = {**old, **patch.get('currentState', {})}
            if playing and setup_pairs == 8 and old['turnState'] != 0 and cur['turnState'] != 3 and cur['completedTurns'] != old['completedTurns']:
                native.extend([ev('TurnEnded', player_id=pid[old['currentTurnPlayerColor']], turn_no=old['completedTurns']-8),
                               ev('TurnStarted', player_id=pid[cur['currentTurnPlayerColor']], turn_no=cur['completedTurns']-8)])
            merge(state, patch)
            # Reconstruct resource hands from the full state, never from engine output.
            expected = {
                'resources': [resources(state['playerStates'][str(c)]['resourceCards']['cards']) for c in order],
                'bank': {RES[int(k)]:v for k,v in state['bankState']['resourceCards'].items()},
                'roads': [state['mechanicLongestRoadState'][str(c)].get('longestRoad',0) for c in order],
                'road_owner': next((pid[c] for c in order if state['mechanicLongestRoadState'][str(c)].get('hasLongestRoad')),None),
                'army_owner': next((pid[c] for c in order if state['mechanicLargestArmyState'][str(c)].get('hasLargestArmy')),None),
                'dev': [state['mechanicDevelopmentCardsState']['players'][str(c)]['developmentCards']['cards'] for c in order],
                'used': [state['mechanicDevelopmentCardsState']['players'][str(c)].get('developmentCardsUsed',[]) for c in order],
                'builds': [[sum(v.get('owner')==c and v.get('buildingType')==b for v in state['mapState']['tileCornerStates'].values()) for b in (1,2)] + [sum(v.get('owner')==c for v in state['mapState']['tileEdgeStates'].values())] for c in order],
                'ratios': [{RES[int(k)]:v for k,v in state['playerStates'][str(c)]['bankTradeRatiosState'].items()} for c in order],
            }
            # Native compound actions have no intermediate state representation.
            boundary = not pending_settlement and dev_pending is None
            steps.append({'source_index':idx,'events':native,'expected':expected if boundary else None})
        except (ValueError, KeyError, IndexError, TypeError) as e:
            error = {'source_index':idx,'reason':str(e)}
            break
    if not error and pending_settlement and dev_pending is None:
        for c,pos in pending_settlement.items():
            steps[pending_settlement_index[c]]['events'].insert(0,ev('InitialSettlementBuilt',player_id=pid[c],settlement=pos))
        steps[-1]['expected']=expected
        pending_settlement.clear()
    if not error and (pending_settlement or dev_pending):
        error = {'source_index':len(h['events']), 'reason':f'history ended during compound action: settlement={bool(pending_settlement)}, dev={dev_pending}'}
    deck = [11]*14+[12]*5+[13]*2+[14]*2+[15]*2
    for card in draws: deck.remove(card)
    deck += list(reversed(draws))
    return {'id':str(d['databaseGameId']), 'map':m, 'deck':[DEV[c] for c in deck],
            'steps':steps, 'conversion_error':error, 'source_events':len(h['events']),
            'winner_score':next((sum(v * {0:1,1:2,2:1,3:2,4:2}.get(int(k),0) for k,v in p.get('victoryPoints',{}).items()) for p in h['endGameState'].get('players',{}).values() if p.get('winningPlayer')),0),
            'winner':next((pid[int(c)] for c,p in h['endGameState'].get('players',{}).items() if p.get('winningPlayer')),None)}


def canonicalize_for_persistence(game):
    """Rotate native coordinates 60 degrees to match layout.v2 port slots.

    This is only used for persistence exports. Corpus comparisons keep the
    original coordinate orientation, since the archived road search is buggy.
    Raw map coordinates are transformed by the Rust board loader via the flag.
    """
    def rotate(value):
        if isinstance(value, dict):
            if set(value)=={'q','r'}:
                q,r=value['q'],value['r']
                return {'q':-r,'r':q+r}
            return {k:rotate(v) for k,v in value.items()}
        if isinstance(value, list):return [rotate(v) for v in value]
        return value
    out=rotate(game)
    out['canonical_layout']=True
    return out
