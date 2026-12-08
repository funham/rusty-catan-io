#!/usr/bin/env python3
"""Run every archive file through disjoint replay workers; fail on any divergence."""
import argparse
import collections
import json
import hashlib
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--games', type=Path, required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--workers', type=int, default=4)
    parser.add_argument('--build', action='store_true')
    parser.add_argument('--golden', type=Path, help='Compare the verified report with a frozen corpus regression')
    args = parser.parse_args()
    if args.workers < 1:
        parser.error('--workers must be positive')
    games, out = args.games.resolve(), args.out.resolve()
    if not any(games.glob('*.json')):
        parser.error('no game files found')
    out.mkdir(parents=True, exist_ok=True)
    if args.build:
        subprocess.run(['cargo', 'build', '--offline', '--release', '--manifest-path', str(ROOT/'Cargo.toml'), '-p', 'catan-runtime', '--example', 'colonist_replay'], check=True)
    processes = []
    logs = []
    try:
        for shard in range(args.workers):
            log = (out/f'shard-{shard}.log').open('w')
            logs.append(log)
            command = [sys.executable, str(Path(__file__).with_name('run.py')), '--engine', str(ROOT), '--games', str(games), '--limit', '0', '--shards', str(args.workers), '--shard', str(shard), '--out', str(out/f'shard-{shard}')]
            processes.append(subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT))
        codes = [process.wait() for process in processes]
        if any(codes):
            raise RuntimeError(f'replay worker failures: {codes}; see shard logs')
    finally:
        for process in processes:
            if process.poll() is None:
                process.terminate()
        for log in logs:
            log.close()
    counts = collections.Counter()
    issues = collections.Counter()
    examples = {}
    for shard in range(args.workers):
        result = json.loads((out/f'shard-{shard}/summary.json').read_text())
        counts.update(result['counts'])
        issues.update(result['issue_counts'])
        examples.update(result['examples'])
    records=[]
    for shard in range(args.workers):
        with (out/f'shard-{shard}/results.jsonl').open() as stream:
            records.extend(json.loads(line) for line in stream)
    records.sort(key=lambda result:int(result['id']))
    result_digest=hashlib.sha256(json.dumps(records,sort_keys=True,separators=(',',':')).encode()).hexdigest()
    summary = {
        'counts': dict(counts), 'issue_counts': dict(issues), 'examples': examples, 'result_digest':result_digest,
        'workers': args.workers, 'engine_branch': subprocess.check_output(['git', 'branch', '--show-current'], cwd=ROOT, text=True).strip(),
        'engine_revision': subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip(),
        'harvest_mode': 'strict', 'selection': 'all archive files; unsupported settings recorded explicitly',
        'verification': 'native event replay and independent state/rule comparisons; not complete command-phase parity',
    }
    (out/'summary.json').write_text(json.dumps(summary, indent=2)+'\n')
    print(json.dumps(summary, indent=2))
    if issues or counts.get('complete', 0) != counts.get('eligible', 0):
        raise SystemExit(1)
    if args.golden:
        golden=json.loads(args.golden.read_text())
        for key in ['counts','issue_counts','result_digest']:
            if golden[key]!=summary[key]:
                raise SystemExit(f'corpus golden mismatch: {key}')


if __name__ == '__main__':
    main()
