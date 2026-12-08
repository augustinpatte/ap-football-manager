#!/usr/bin/env python3
"""BETA13/RELEASE14: one markdown row per long_career_study log with the ten-season picture.

usage: career_table.py <log.stdout> [more.stdout ...]
"""
import re
import sys
from collections import defaultdict


def parse(path):
    rows = defaultdict(lambda: defaultdict(list))
    for line in open(path):
        if not line.startswith("C10|"):
            continue
        parts = line.rstrip("\n").split("|", 4)
        if len(parts) == 5 and parts[3].isdigit():
            rows[int(parts[3])][parts[2]].append(parts[4])
    return rows


def f(pattern, text, default=float("nan")):
    m = re.search(pattern, text)
    return float(m.group(1)) if m else default


print("| career | permanent transfers per season (summer + winter) | free-agent pool at each season end | newgens in / retired out per rollover | envelope ÷ revenue, major (season 1 → 10) | clubs in debt per season | senior ovr p50 / p95 (s1 → s10) | system cash B (s1 → s10) | day ms p50 / p95 · window day p50 | rollover s (median) | save / load s (median) |")
print("|---|---|---|---|---|---|---|---|---|---|---|")
for path in sys.argv[1:]:
    rows = parse(path)
    name = path.split("/")[-1].replace(".stdout", "")
    seasons = sorted(s for s in rows if s > 0)
    perm = " ".join(f"{int(f(r'permanent=(\d+)', ' '.join(rows[s]['market'])))}" for s in seasons)
    sw = " ".join(
        f"{int(f(r'summer:transfers=(\d+)', ' '.join(rows[s]['market'])))}+{int(f(r'winter:transfers=(\d+)', ' '.join(rows[s]['market'])))}" for s in seasons
    )
    fa = " ".join(str(int(f(r"free_agents=(\d+)", " ".join(rows[s]["ecosystem"])))) for s in seasons)
    new = " ".join(
        f"{int(f(r'\+newgens=(\d+)', ' '.join(rows[s]['population_rollover'])))}/{int(f(r'-retired=(\d+)', ' '.join(rows[s]['population_rollover'])))}" for s in seasons
    )
    env = [f(r"envelope_to_revenue=([\d.]+)", next((l for l in rows[s]["economy_class"] if "class=major" in l), "")) for s in (seasons[0], seasons[-1])]
    debt = " ".join(str(int(f(r"debt_clubs=(\d+)", " ".join(rows[s]["finance"])))) for s in seasons)
    ovr = [
        (f(r"ovr_seniors\[p5=\d+ p50=(\d+)", " ".join(rows[s]["ecosystem"])), f(r"ovr_seniors\[p5=\d+ p50=\d+ p95=(\d+)", " ".join(rows[s]["ecosystem"])))
        for s in (seasons[0], seasons[-1])
    ]
    cash = [f(r"system_cash_M=([\d.-]+)", " ".join(rows[s]["economy"])) / 1000 for s in (seasons[0], seasons[-1])]
    day = [f(r"day_ms\[p50=([\d.]+)", " ".join(rows[s]["perf"])) for s in seasons]
    p95 = [f(r"day_ms\[p50=[\d.]+ p95=([\d.]+)", " ".join(rows[s]["perf"])) for s in seasons]
    win = [f(r"window_day_ms\[p50=([\d.]+)", " ".join(rows[s]["perf"])) for s in seasons]
    roll = sorted(f(r"rollover_s=([\d.]+)", " ".join(rows[s]["rollover"])) for s in seasons)
    save = sorted(f(r"save_s=([\d.]+)", " ".join(rows[s]["persistence"])) for s in seasons)
    load = sorted(f(r"load_s=([\d.]+)", " ".join(rows[s]["persistence"])) for s in seasons)
    med = lambda xs: xs[len(xs) // 2]
    print(
        f"| {name} | {perm}<br>({sw}) | {fa} | {new} | {env[0]:.2f} → {env[1]:.2f} | {debt} | {ovr[0][0]:.0f} / {ovr[0][1]:.0f} → {ovr[1][0]:.0f} / {ovr[1][1]:.0f} | {cash[0]:.1f} → {cash[1]:.1f} | "
        f"{med(sorted(day)):.0f} / {med(sorted(p95)):.0f} · {med(sorted(win)):.0f} | {med(roll):.1f} | {med(save):.1f} / {med(load):.1f} |"
    )
