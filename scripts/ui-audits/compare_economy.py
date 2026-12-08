#!/usr/bin/env python3
"""BETA13 A1: one table per career comparing two long_career_study logs season by season.

usage: compare_economy.py <baseline.stdout> <candidate.stdout> [label]
Reads only the C10| lines: permanent transfers (summer / winter), free-agent signings are the
`market` and `ecosystem` lines, the envelope and its ratio to revenue per size class the
`economy_class` lines, the cash and debt the `finance` lines, the rating of the senior population the
`ecosystem` lines, and every C10_VIOLATION.
"""
import re
import sys
from collections import defaultdict


def lines(path):
    rows = defaultdict(lambda: defaultdict(list))
    violations = 0
    for line in open(path):
        if "C10_VIOLATION" in line:
            violations += 1
        if not line.startswith("C10|"):
            continue
        parts = line.rstrip("\n").split("|", 4)
        if len(parts) < 5 or not parts[3].isdigit():
            continue
        rows[int(parts[3])][parts[2]].append(parts[4])
    return rows, violations


def num(pattern, text, default=float("nan")):
    m = re.search(pattern, text)
    return float(m.group(1)) if m else default


def summary(path):
    rows, violations = lines(path)
    out = {}
    for season, kinds in sorted(rows.items()):
        if season == 0:
            continue
        market = " ".join(kinds.get("market", [""]))
        row = {
            "permanent": num(r"permanent=(\d+)", market),
            "summer": num(r"summer:transfers=(\d+)", market),
            "winter": num(r"winter:transfers=(\d+)", market),
            "debt": num(r"debt_clubs=(\d+)", " ".join(kinds.get("finance", [""]))),
            "ovr_p50": num(r"ovr_seniors\[p5=\d+ p50=(\d+)", " ".join(kinds.get("ecosystem", [""]))),
            "ovr_p95": num(r"ovr_seniors\[p5=\d+ p50=\d+ p95=(\d+)", " ".join(kinds.get("ecosystem", [""]))),
            "free_agents": num(r"free_agents=(\d+)", " ".join(kinds.get("ecosystem", [""]))),
            "system_cash": num(r"system_cash_M=([\d.-]+)", " ".join(kinds.get("economy", [""]))),
        }
        for line in kinds.get("economy_class", []):
            name = re.search(r"class=(\w+)", line).group(1)
            row[f"env_rev_{name}"] = num(r"envelope_to_revenue=([\d.]+)", line)
            row[f"spend_rev_{name}"] = num(r"transfer_spend_to_revenue=([\d.]+)", line)
            row[f"envelope_{name}"] = num(r"envelope_M\[[^\]]*sum=(\d+)\]", line)
        out[season] = row
    return out, violations


def main():
    base_path, new_path = sys.argv[1], sys.argv[2]
    label = sys.argv[3] if len(sys.argv) > 3 else new_path
    base, bv = summary(base_path)
    new, nv = summary(new_path)
    print(f"\n#### {label}  (C10_VIOLATION lines: baseline {bv}, candidate {nv})\n")
    print("| season | permanent transfers base → new | winter base → new | free agents base → new | envelope / revenue (major · middle · small) base → new | transfer spend / revenue (major · middle · small) base → new | clubs in debt base → new | senior ovr p50 / p95 base → new | system cash B base → new |")
    print("|---|---|---|---|---|---|---|---|---|")

    def pair(a, b, f="{:.0f}"):
        return f"{f.format(a)} → {f.format(b)}"

    for season in sorted(set(base) & set(new)):
        b, n = base[season], new[season]
        ratio = lambda r, key: " · ".join(f"{r.get(f'{key}_{c}', float('nan')):.2f}" for c in ("major", "middle", "small"))
        print(
            f"| {season} | {pair(b['permanent'], n['permanent'])} | {pair(b['winter'], n['winter'])} | "
            f"{pair(b['free_agents'], n['free_agents'])} | {ratio(b, 'env_rev')} → {ratio(n, 'env_rev')} | "
            f"{ratio(b, 'spend_rev')} → {ratio(n, 'spend_rev')} | {pair(b['debt'], n['debt'])} | "
            f"{b['ovr_p50']:.0f} / {b['ovr_p95']:.0f} → {n['ovr_p50']:.0f} / {n['ovr_p95']:.0f} | "
            f"{b['system_cash'] / 1000:.1f} → {n['system_cash'] / 1000:.1f} |"
        )
    tail = lambda d, k, seasons: sum(d[s][k] for s in seasons if s in d)
    early, late = (3, 4, 5), (8, 9, 10)
    for name, d in (("baseline", base), ("candidate", new)):
        print(f"\n{name}: permanent transfers seasons 8-10 / 3-5 = {tail(d, 'permanent', late) / max(1, tail(d, 'permanent', early)):.2f}")


main()
