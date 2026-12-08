#!/usr/bin/env python3
"""FINAL15: per-season economy tables from long_career_study stdout logs.

usage: economy_table.py <label>=<stdout file> [<label>=<stdout file> ...]

One table per log: season, clubs in debt (of N), median and 95th-percentile wage bill / wage budget, clubs over
110 % of budget, the world's aggregate cash (B), permanent transfers, the AI wage-watch breaches of the season
(count and added weekly wages, when the log has the observer), and the observer's final verdicts.
"""
import re
import sys


def parse(path):
    rows, verdicts, breach_lines = {}, [], []
    clubs = None
    for line in open(path, encoding="utf-8", errors="replace"):
        parts = line.rstrip("\n").split("|")
        if line.startswith("C10_VIOLATION"):
            m = re.search(r"\|(\d+)\|(\d+) unauthorized AI wage increases .*\(\+(\d+) a week", line)
            if m:
                rows.setdefault(int(m.group(1)), {})["breaches"] = (int(m.group(2)), int(m.group(3)))
            continue
        if line.startswith("C10_ECON_HEALTH"):
            verdicts.append(line.strip())
            continue
        if len(parts) < 5 or parts[0] != "C10":
            continue
        kind, season = parts[2], parts[3]
        body = "|".join(parts[4:])
        if kind == "finance" and season.isdigit():
            r = rows.setdefault(int(season), {})
            m = re.search(r"clubs=(\d+).*debt_clubs=(\d+) wage_ratio\[p50=([\d.]+) p95=([\d.]+) max=([\d.]+)\] over110=(\d+)", body)
            if m:
                clubs = int(m.group(1))
                r.update(debt=int(m.group(2)), p50=float(m.group(3)), p95=float(m.group(4)), over=int(m.group(6)))
        elif kind == "economy" and season.isdigit():
            m = re.search(r"system_cash_M=(-?[\d.]+)", body)
            if m:
                rows.setdefault(int(season), {})["cash"] = float(m.group(1)) / 1000
        elif kind == "market" and season.isdigit():
            m = re.search(r"permanent=(\d+)", body)
            if m:
                rows.setdefault(int(season), {})["perm"] = int(m.group(1))
        elif kind == "econ_verdict":
            verdicts.append(body)
        elif kind == "wage_growth" and season.isdigit():
            m = re.search(r"breaches=(\d+)", body)
            if m:
                rows.setdefault(int(season), {}).setdefault("breaches_n", int(m.group(1)))
    return clubs, rows, verdicts


def main():
    for spec in sys.argv[1:]:
        label, path = spec.split("=", 1)
        clubs, rows, verdicts = parse(path)
        print(f"\n#### {label}\n")
        print("| season | clubs in debt | wage/budget p50 | p95 | clubs >110 % | system cash B | permanent transfers | AI wage breaches (n, +/wk) |")
        print("|---|---|---|---|---|---|---|---|")
        for s in sorted(rows):
            r = rows[s]
            b = r.get("breaches")
            breach = f"{b[0]}, +{b[1]:,}" if b else (str(r.get("breaches_n", "–")) if "breaches_n" in r else "–")
            print(
                f"| {s} | {r.get('debt', '–')} of {clubs} | {r.get('p50', '–')} | {r.get('p95', '–')} | {r.get('over', '–')} | "
                f"{r.get('cash', float('nan')):.1f} | {r.get('perm', '–')} | {breach} |"
            )
        for v in verdicts:
            print(f"\n`{v[:900]}`")


main()
