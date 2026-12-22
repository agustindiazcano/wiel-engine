#!/usr/bin/env python3
"""Aggregates results/raw/*.csv into markdown tables (results/tables.md) and results/summary.json.
Percentiles are computed over all measured frames pooled across the (>=3) runs; `run p50 spread` is the
min..max of the per-run medians, which shows run-to-run noise."""
import csv, glob, os, json, collections, statistics, sys

RAW = os.path.join(os.path.dirname(__file__), '..', 'results', 'raw')
ENG_LABEL = {('wiel', 'webgpu-wasm'): 'Wiel WASM/WebGPU', ('three-webgpu', 'webgpu'): 'Three.js WebGPU', ('three-webgl2', 'webgl2'): 'Three.js WebGL2 (ref)',
             ('wiel', 'native'): 'Wiel native/Vulkan (control)', ('wiel', 'wasm-sim-only'): 'shared solver WASM', }

def pct(v, p):
    v = sorted(v)
    return v[min(len(v) - 1, int(len(v) * p))]

def load():
    cases = collections.defaultdict(list)
    meta = {}
    for f in sorted(glob.glob(RAW + '/*.csv')):
        base = os.path.basename(f)[:-4]
        tag = base.split('_')[-1]
        with open(f) as fh:
            rows = list(csv.DictReader(fh))
        if not rows:
            continue
        r0 = rows[0]
        key = (r0['engine'], r0['backend'], r0['scene'], int(r0['n']), r0['mode'], r0['opts'], int(r0['cam']), tag, base)
        cases[key] = rows
        mf = f[:-4] + '.meta.json'
        if os.path.exists(mf):
            meta[key] = json.load(open(mf))
    return cases, meta

def stats(rows, col):
    v = [float(r[col]) for r in rows]
    runs = collections.defaultdict(list)
    for r in rows:
        runs[r['run']].append(float(r[col]))
    med = [statistics.median(x) for x in runs.values()]
    return dict(n=len(v), p50=pct(v, .5), p95=pct(v, .95), p99=pct(v, .99), mean=sum(v) / len(v), runs=len(runs), lo=min(med), hi=max(med))

def fmt(x, d=2):
    return ('%.' + str(d) + 'f') % x

def label(key):
    return ENG_LABEL.get((key[0], key[1]), key[0] + '/' + key[1])

def main():
    cases, meta = load()
    out = []
    summary = []
    def table(title, header, rows_):
        out.append('\n### ' + title + '\n')
        out.append('| ' + ' | '.join(header) + ' |')
        out.append('|' + '|'.join(['---'] * len(header)) + '|')
        for r in rows_:
            out.append('| ' + ' | '.join(str(c) for c in r) + ' |')

    # ---- sim-only
    rows_ = []
    for key, rows in sorted(cases.items(), key=lambda kv: (kv[0][2], kv[0][3])):
        if key[4] != 'sim':
            continue
        s = stats(rows, 'sim_ms')
        ph = collections.defaultdict(list)
        for r in rows:
            ph[r['phase']].append(r)
        mx_c = max(int(r['contacts']) for r in rows)
        rows_.append([label(key), key[2], key[3], s['n'], fmt(s['p50'], 3), fmt(s['p95'], 3), fmt(s['p99'], 3), '%s..%s' % (fmt(s['lo'], 3), fmt(s['hi'], 3)), max(int(r['bodies']) for r in rows), max(int(r['active']) for r in rows), mx_c])
        summary.append(dict(kind='sim', engine=label(key), scene=key[2], n=key[3], **{k: s[k] for k in ('p50', 'p95', 'p99')}))
    table('Simulation only (ms per 60 Hz step, all steps of the timeline, 3 runs pooled)', ['stack', 'scene', 'n', 'samples', 'p50', 'p95', 'p99', 'run p50 spread', 'bodies', 'max active', 'max contacts'], rows_)

    # ---- render / full per scene
    for mode, title in (('render', 'Render only (replay of the recorded state)'), ('full', 'Full frame (sim + render, fixed 1/60 step)')):
        rows_ = []
        for key, rows in sorted(cases.items(), key=lambda kv: (kv[0][2], kv[0][3], kv[0][7], kv[0][0], kv[0][1])):
            if key[4] != mode:
                continue
            s = stats(rows, 'frame_ms'); sub = stats(rows, 'submit_ms'); w = stats(rows, 'wait_ms')
            st = stats(rows, 'sim_ms')
            r = rows[len(rows) // 2]
            fps = 1000.0 / s['p50']
            lab = label(key) + (' +cull' if 'cull' in key[5] else '') + (' [%s]' % ','.join(o for o in key[5].split('+') if o not in ('bloom', 'shadows', 'cull')) if any(o not in ('bloom', 'shadows', 'cull') for o in key[5].split('+')) else '')
            rows_.append([key[2], key[3], key[7], lab, s['n'], fmt(fps, 1), fmt(s['p50'], 1), fmt(s['p95'], 1), fmt(s['p99'], 1), '%s..%s' % (fmt(s['lo'], 1), fmt(s['hi'], 1)), fmt(sub['p50'], 2), fmt(w['p50'], 1), fmt(st['p50'], 3) if mode == 'full' else '-', r['draws'], r['visible'], r['triangles']])
            summary.append(dict(kind=mode, engine=lab, scene=key[2], n=key[3], tag=key[7], fps=fps, p50=s['p50'], p95=s['p95'], p99=s['p99'], submit_p50=sub['p50'], wait_p50=w['p50']))
        table(title + ' - 640x360, MSAA 4x, shadows 2048, bloom; CPU-rendered (SwiftShader). Times in ms', ['scene', 'n', 'case', 'engine', 'samples', 'FPS(p50)', 'p50', 'p95', 'p99', 'run p50 spread', 'CPU submit p50', 'GPU wait p50', 'sim p50', 'draws', 'visible inst.', 'triangles'], rows_)

    # ---- per phase tables for physics scenes (full frame)
    rows_ = []
    for key, rows in sorted(cases.items(), key=lambda kv: (kv[0][2], kv[0][3], kv[0][0])):
        if key[4] != 'full' or key[2] not in ('balls', 'boxes', 'ragdolls', 'water'):
            continue
        by = collections.OrderedDict()
        for r in rows:
            by.setdefault(r['phase'], []).append(r)
        for ph, rs in by.items():
            s = stats(rs, 'frame_ms'); sm = stats(rs, 'sim_ms')
            rows_.append([key[2], key[3], label(key) + (' [%s]' % key[5] if key[5] not in ('bloom+shadows',) else ''), ph, fmt(s['p50'], 1), fmt(s['p95'], 1), fmt(s['p99'], 1), fmt(sm['p50'], 3), max(int(r['active']) for r in rs), max(int(r['contacts']) for r in rs)])
    table('Full frame by phase (physics scenes)', ['scene', 'n', 'engine', 'phase', 'frame p50', 'p95', 'p99', 'sim p50', 'max active bodies', 'max contacts'], rows_)

    # ---- download size / ttff
    rows_ = []
    seen = set()
    for key, m in sorted(meta.items(), key=lambda kv: kv[0][0]):
        if key[4] == 'sim' or key[0] in seen:
            continue
        seen.add(key[0])
        res = m['resources']
        tot = sum(r['bytes'] for r in res); gz = sum(r['gzip'] for r in res); br = sum(r['brotli'] for r in res)
        rows_.append([label(key), len(res), '%.0f KB' % (tot / 1024), '%.0f KB' % (gz / 1024), '%.0f KB' % (br / 1024), '%.0f ms' % m['ttff_ms'], '%.0f ms' % m['create_ms'], m['browser']])
    table('Web download size and time to first frame (first run, includes shader/pipeline compile on CPU)', ['engine', 'files', 'raw', 'gzip -9', 'brotli', 'time to first frame', 'init+create', 'browser'], rows_)
    open(os.path.join(RAW, '..', 'tables.md'), 'w').write('\n'.join(out) + '\n')
    json.dump(summary, open(os.path.join(RAW, '..', 'summary.json'), 'w'), indent=1)
    print('\n'.join(out))

if __name__ == '__main__':
    main()
