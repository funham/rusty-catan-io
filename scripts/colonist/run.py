#!/usr/bin/env python3
"""Replay Colonist histories against this checkout or an explicitly selected engine."""
import argparse
import collections
import json
import hashlib
from pathlib import Path
import subprocess
import sys
from convert import convert, eligible, canonicalize_for_persistence

ROOT = Path(__file__).resolve().parents[2]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--engine',type=Path,help='Existing engine checkout; --build compiles without replacing its source')
    ap.add_argument('--shard',type=int,default=0)
    ap.add_argument('--shards',type=int,default=1)
    ap.add_argument('--games', type=Path, default=ROOT/'tmp/colonist-dataset/games')
    ap.add_argument('--out', type=Path, default=ROOT/'tmp/colonist-dataset/replay')
    ap.add_argument('--limit', type=int, default=1000, help='0 = all eligible games')
    ap.add_argument('--build', action='store_true')
    ap.add_argument('--sample', action='store_true', help='deterministic SHA-256 filename order, spread across the corpus')
    ap.add_argument('--continue-harvest', action='store_true', help='record harvest differences, then apply recorded distributions to audit later events')
    ap.add_argument('--game-id', help='replay one eligible game and export native persistence')
    args = ap.parse_args()
    if args.shards < 1 or not 0 <= args.shard < args.shards or args.limit < 0:
        ap.error('invalid shard or limit')
    engine = args.engine.resolve() if args.engine else ROOT
    if args.build:
        subprocess.run(['cargo', 'build', '--offline', '--release', '--manifest-path', str(engine/'Cargo.toml'), '-p', 'catan-runtime', '--example', 'colonist_replay'], check=True)
    binary = engine/'target/release/examples/colonist_replay'
    args.out.mkdir(parents=True, exist_ok=True)
    proc = subprocess.Popen([str(binary)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    counts = collections.Counter()
    issues = collections.Counter()
    examples = {}
    inventory = collections.defaultdict(collections.Counter)
    date_min = date_max = None
    n = 0
    paths = sorted(args.games.glob(f'{args.game_id}.json' if args.game_id else '*.json'))
    paths=paths[args.shard::args.shards]
    if args.sample: paths.sort(key=lambda p: hashlib.sha256(p.name.encode()).digest())
    with (args.out/'results.jsonl').open('w') as result_file:
        for path in paths:
            if args.limit and n >= args.limit: break
            d = json.loads(path.read_bytes())['data']
            counts['inspected'] += 1
            h = d['eventHistory']
            inventory['players'][str(len(d['playOrder']))] += 1
            for key in ['modeSetting','extensionSetting','scenarioSetting','mapSetting','diceSetting','victoryPointsToWin','cardDiscardLimit','friendlyRobber']:
                inventory[key][str(d['gameSettings'].get(key))] += 1
            counts['source_events'] += len(h['events'])
            date_min = min(date_min or h['startTime'],h['startTime'])
            date_max = max(date_max or h['startTime'],h['startTime'])
            if not eligible(d):
                counts['excluded_settings'] += 1
                result_file.write(json.dumps({'id':str(d['databaseGameId']),'status':'unsupported_settings','settings':d['gameSettings']})+'\n')
                continue
            counts['eligible'] += 1
            if args.limit and n >= args.limit: continue
            n += 1
            try:
                converted = convert(d)
                converted['continue_harvest'] = args.continue_harvest
                if args.game_id:
                    converted = canonicalize_for_persistence(converted)
                    converted['export_dir'] = str((args.out/'native'/str(d['databaseGameId'])).resolve())
                proc.stdin.write(json.dumps(converted, separators=(',',':'))+'\n'); proc.stdin.flush()
                line = proc.stdout.readline()
                if not line: raise RuntimeError(f'replay process exited: {proc.poll()}')
                result = json.loads(line)
            except (ValueError, KeyError, TypeError, IndexError) as e:
                result = {'id':str(d['databaseGameId']), 'status':'converter_error', 'error':str(e)}
            result_file.write(json.dumps(result)+'\n'); result_file.flush()
            counts[result['status']] += 1
            counts['applied_events'] += result.get('applied_events',0)
            counts['checked_boundaries'] += result.get('checked_boundaries',0)
            if not result.get('issues') and result['status']=='complete':
                counts['complete_without_issues'] += 1
            for issue in result.get('issues',[]):
                kind = issue['kind']; issues[kind] += 1
                if kind not in examples:
                    examples[kind] = {'id':result['id'], **issue}
                    (args.out/f'case-{kind}.json').write_text(json.dumps(converted, separators=(',',':'))+'\n')
            if result['status'] in ('error','converter_error') and result['status'] not in examples:
                examples[result['status']] = result
            if args.game_id:
                (args.out/'converted.json').write_text(json.dumps(converted,indent=2)+'\n')
            if n%100==0: print(f'replayed {n}: {dict(counts)}; issues {dict(issues)}',file=sys.stderr)
    proc.stdin.close(); proc.wait()
    if proc.returncode: raise RuntimeError(f'replay exited with {proc.returncode}')
    summary = {'engine_revision':subprocess.check_output(['git','rev-parse','HEAD'],cwd=engine,text=True).strip(),
               'continue_harvest':args.continue_harvest,
               'selection':('SHA-256 filename order; ' if args.sample else 'sorted game filename; ')+'standard four-player, 10 VP, discard 7, no friendly robber; recorded dice including balanced setting',
               'counts':dict(counts), 'issue_counts':dict(issues), 'examples':examples,
               'date_min':date_min,'date_max':date_max,'settings':{k:dict(v) for k,v in inventory.items()}}
    (args.out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n')
    print(json.dumps({k:v for k,v in summary.items() if k not in ('settings','examples')},indent=2))


if __name__ == '__main__': main()
