#!/usr/bin/env python3
"""Per-season table of one or more long_career_study logs. Usage: summarise_career10.py LOG..."""
import re, sys

def kv(body):
    return dict(re.findall(r'(\w+)=([^\s\[\]|]+)', body))

def block(body, name):
    m = re.search(name + r'\[([^\]]*)\]', body)
    return dict(re.findall(r'(\w+)=(-?[\d.]+)', m.group(1))) if m else {}

for path in sys.argv[1:]:
    rows = {}
    start = ''
    for line in open(path, encoding='utf-8', errors='replace'):
        if not line.startswith('C10|'):
            continue
        parts = line.rstrip('\n').split('|', 4)
        if len(parts) < 5:
            continue
        _, label, kind, season, body = parts
        if kind == 'start':
            start = body[:230]
            continue
        s = int(season)
        r = rows.setdefault(s, {})
        if kind == 'finance':
            r['cash'] = block(body, 'cash_M'); r['debt'] = kv(body).get('debt_clubs'); r['over110'] = kv(body).get('over110')
            r['recon'] = kv(body).get('reconciles'); r['wr'] = block(body, 'wage_ratio'); r['net'] = block(body, 'net_M')
            r['usercash'] = kv(body).get('user_cash_M')
        elif kind == 'ecosystem':
            e = kv(body); r['eco'] = e; r['ovr'] = block(body, 'ovr_seniors'); r['age'] = block(body, 'age_seniors'); r['grp'] = block(body, 'min_group_seniors_ai')
        elif kind == 'market':
            r['market'] = body
        elif kind == 'competitions':
            r['comp'] = kv(body)
        elif kind == 'perf':
            r['perf'] = body
        elif kind == 'rollover':
            r['roll'] = kv(body).get('rollover_s')
        elif kind == 'persistence':
            r.setdefault('pers', []).append(kv(body))
        elif kind == 'size':
            r['size'] = kv(body).get('save_file_mb')
    print('##', path.split('/')[-1], '\n', start)
    print('| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |')
    print('|' + '---|' * 20)
    for s in sorted(rows):
        r = rows[s]
        if 'cash' not in r:
            continue
        e = r.get('eco', {}); c = r['cash']
        m = r.get('market', '')
        w = re.search(r'winter:transfers=(\d+)', m); su = re.search(r'summer:transfers=(\d+)', m)
        perf = r.get('perf', '')
        d50 = re.search(r'day_ms\[p50=([\d.]+) p95=([\d.]+)', perf); w50 = re.search(r'window_day_ms\[p50=([\d.]+)', perf)
        pers = r.get('pers', [])
        sl = '/'.join(f"{p.get('save_s','?')}-{p.get('load_s','?')}" for p in pers[-1:])
        print(f"| {s} | {c.get('p5')}/{c.get('p50')}/{c.get('p95')}/{c.get('max')} | {r['debt']} | {r['over110']} | {r['wr'].get('p95')} | {r['recon']} | {e.get('seniors')}/{e.get('youth')}/{e.get('unregistered')}/{e.get('free_agents')} | {e.get('retired_this_year')} | {e.get('new_players')} | {e.get('floor_top_ups_total')} | {r['ovr'].get('p50')}/{r['ovr'].get('p95')}/{r['ovr'].get('max')} | {r['age'].get('p50')} | {r['grp'].get('gk')}/{r['grp'].get('def')}/{r['grp'].get('mid')}/{r['grp'].get('fwd')} | {su.group(1) if su else '-'}s/{w.group(1) if w else '-'}w | {d50.group(1) if d50 else '-'}/{d50.group(2) if d50 else '-'} | {w50.group(1) if w50 else '-'} | {r.get('roll')} | {sl} | {r.get('size')} |")
    print()
