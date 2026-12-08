#!/usr/bin/env python3
"""Independent edge-simple DFS oracle on Colonist's own corner/edge IDs."""
import argparse
import collections
import json
from pathlib import Path
from convert import corner, edge, merge


def road_oracle(data, index):
    import copy
    state = copy.deepcopy(data['eventHistory']['initialState'])
    for event in data['eventHistory']['events'][:index+1]:
        merge(state,event.get('stateChange',{}))
    m=state['mapState']
    corners={k:frozenset((h['q'],h['r']) for h in corner(v)) for k,v in m['tileCornerStates'].items()}
    ends={k:[c for c,hs in corners.items() if frozenset((h['q'],h['r']) for h in edge(v))<=hs] for k,v in m['tileEdgeStates'].items()}
    assert all(len(v)==2 for v in ends.values())
    out={}
    for player in data['playOrder']:
        roads=[k for k,v in m['tileEdgeStates'].items() if v.get('owner')==player]
        blocked={k for k,v in m['tileCornerStates'].items() if v.get('owner') is not None and v['owner']!=player}
        adjacent=collections.defaultdict(list)
        for k in roads:
            a,b=ends[k];adjacent[a].append((k,b));adjacent[b].append((k,a))
        best=[]
        def dfs(at,used,path):
            nonlocal best
            if len(path)>len(best):best=path
            if path and at in blocked:return
            for e,to in adjacent[at]:
                if e not in used:dfs(to,used|{e},path+[e])
        for c in list(adjacent):dfs(c,set(),[])
        out[str(player)]={'length':len(best),'trail_edges':best,'owned_edges':roads,'blocked_corners':sorted(blocked)}
    return out


if __name__=='__main__':
    ap=argparse.ArgumentParser();ap.add_argument('game',type=Path);ap.add_argument('index',type=int);a=ap.parse_args()
    print(json.dumps(road_oracle(json.loads(a.game.read_bytes())['data'],a.index),indent=2))
