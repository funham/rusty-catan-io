#!/usr/bin/env python3
"""Safely extract and inventory the supplied local game archive."""
import argparse
import collections
import hashlib
import json
from pathlib import Path, PurePosixPath
import tarfile
from convert import eligible


def main():
    ap=argparse.ArgumentParser();ap.add_argument('archive',type=Path);ap.add_argument('--out',type=Path,required=True);a=ap.parse_args()
    a.out.mkdir(parents=True,exist_ok=True)
    counts=collections.Counter();settings=collections.defaultdict(collections.Counter);lo=hi=None
    digest=hashlib.sha256()
    with a.archive.open('rb') as f:
        for chunk in iter(lambda:f.read(1024*1024),b''):digest.update(chunk)
    seen=set()
    with tarfile.open(a.archive,'r|gz') as archive:
        for member in archive:
            if member.isdir():continue
            p=PurePosixPath(member.name)
            if not member.isfile() or p.is_absolute() or '..' in p.parts or len(p.parts)!=2 or p.parts[0]!='games' or p.suffix!='.json':
                raise ValueError(f'Unexpected archive member: {member.name}')
            if member.name in seen:raise ValueError(f'Duplicate member: {member.name}')
            seen.add(member.name)
            raw=archive.extractfile(member).read()
            dest=a.out.joinpath(*p.parts);dest.parent.mkdir(exist_ok=True)
            if not dest.exists() or dest.stat().st_size!=len(raw):dest.write_bytes(raw)
            d=json.loads(raw)['data'];h=d['eventHistory']
            assert p.stem==str(d['databaseGameId'])
            counts['games']+=1;counts['bytes']+=len(raw);counts['events']+=len(h['events']);counts['turns']+=h['endGameState'].get('totalTurnCount',0)
            counts['eligible_base4']+=eligible(d)
            counts['all_perspectives_listed']+=set(h.get('eventsPerspectives',[]))==set(d['playOrder'])
            counts['has_chat']+=any('gameChatState' in e.get('stateChange',{}) for e in h['events'])
            settings['players'][str(len(d['playOrder']))]+=1
            for key in ['modeSetting','extensionSetting','scenarioSetting','mapSetting','diceSetting','victoryPointsToWin','cardDiscardLimit','friendlyRobber','gameType']:
                settings[key][str(d['gameSettings'].get(key))]+=1
            lo=min(lo or h['startTime'],h['startTime']);hi=max(hi or h['startTime'],h['startTime'])
    result={'archive':str(a.archive.resolve()),'archive_bytes':a.archive.stat().st_size,'sha256':digest.hexdigest(),'counts':dict(counts),'date_min':lo,'date_max':hi,'settings':{k:dict(v) for k,v in settings.items()}}
    (a.out/'inventory.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps(result,indent=2))


if __name__=='__main__':main()
