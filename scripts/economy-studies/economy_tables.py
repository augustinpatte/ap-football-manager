#!/usr/bin/env python3
"""BALANCE11: markdown tables from long_career_study .stdout logs.

usage: economy_tables.py economy|market|population file.stdout [file2.stdout ...]
Reads only the C10| lines. `economy` prints, per season: the world's cash identity by kind (billions of
euros), the surplus as a share of revenue, system cash, clubs in debt, the median club's cash, and by club
size (major = top 10 % by reputation, middle = next 40 %, small = the rest) the wage-to-revenue ratio, the
operating result per club and transfer spend to revenue.
"""
import re
import sys
import collections


def load(path):
    rows = collections.defaultdict(lambda: collections.defaultdict(list))
    for line in open(path):
        if not line.startswith("C10|"):
            continue
        parts = line.rstrip("\n").split("|", 4)
        if len(parts) < 5:
            continue
        try:
            season = int(parts[3])
        except ValueError:
            continue
        rows[season][parts[2]].append(parts[4])
    return rows


def num(pattern, text, default=float("nan")):
    m = re.search(pattern, text)
    return float(m.group(1)) if m else default


def economy(path):
    rows = load(path)
    print(f"\n#### {path.split('/')[-1]}\n")
    print("| season | revenue B | wages B | staff B | upkeep B | surplus B | surplus % rev | system cash B | clubs in debt | median cash M | wage/rev maj / mid / small | op. result per club M maj / mid / small | transfer spend/rev maj / mid / small |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for s in sorted(rows):
        r = rows[s]
        if "economy" not in r:
            continue
        e = r["economy"][0]
        flows = dict(x.split("=") for x in re.search(r"flows_M\[(.*?)\]", e).group(1).split())
        f = {k: float(v) for k, v in flows.items()}
        revenue = f["matchday"] + f["sponsorship"] + f["prize"]
        wages, staff, upkeep = -f["player_wages"], -f["staff_wages"], -f["upkeep"]
        change = num(r"system_cash_change_M=([-\d.]+)", e)
        cash = num(r"system_cash_M=([-\d.]+)", e)
        fin = r["finance"][0] if "finance" in r else ""
        debt = int(num(r"debt_clubs=(\d+)", fin, -1))
        median = num(r"p50=([-\d.]+)", re.search(r"cash_M\[(.*?)\]", fin).group(1)) if fin else float("nan")
        cls = {}
        for c in r.get("economy_class", []):
            name = re.search(r"class=(\w+)", c).group(1)
            cls[name] = (
                num(r"wages_to_revenue=([\d.]+)", c),
                num(r"operating_result=([-\d.]+)", c),
                num(r"transfer_spend_to_revenue=([\d.]+)", c),
            )
        def tri(i, fmt):
            return " / ".join(fmt.format(cls[n][i]) if n in cls else "?" for n in ("major", "middle", "small"))
        print(
            f"| {s} | {revenue/1e3:.2f} | {wages/1e3:.2f} | {staff/1e3:.2f} | {upkeep/1e3:.2f} | {change/1e3:.2f} | {100*change/revenue:.0f} % | {cash/1e3:.1f} | {debt} | {median:.0f} | "
            f"{tri(0, '{:.2f}')} | {tri(1, '{:.1f}')} | {tri(2, '{:.2f}')} |"
        )


def market(path):
    rows = load(path)
    print(f"\n#### {path.split('/')[-1]}\n")
    print("| season | permanent transfers | summer | winter | free-agent signings | resold or released within 180 days of arriving | winter club-days selected / all | winter urgent need share |")
    print("|---|---|---|---|---|---|---|---|")
    for s in sorted(rows):
        r = rows[s]
        m = r.get("market_calendar", [""])[0]
        p = r.get("market_participation", [""])[0]
        parts = {}
        for chunk in re.findall(r"(summer|winter|other):([^|\]]*)", m):
            parts[chunk[0]] = chunk[1]
        def g(window, key):
            return int(num(key + r"=(\d+)", parts.get(window, ""), 0))
        perm = {w: g(w, "transfers") for w in ("summer", "winter", "other")}
        fa = sum(g(w, "free_agent_signings") for w in ("summer", "winter", "other"))
        quick = sum(g(w, "released_within_180d_of_arriving") + g(w, "sold_within_180d_of_arriving") for w in ("summer", "winter", "other"))
        part = {}
        for chunk in re.findall(r"(summer|winter):([^|\]]*)", p):
            part[chunk[0]] = chunk[1]
        wsel = int(num(r"selected=(\d+)", part.get("winter", ""), 0))
        wall = int(num(r"club_days=(\d+)", part.get("winter", ""), 0))
        wpos = int(num(r"positional_need=(\d+)", part.get("winter", ""), 0))
        wsq = int(num(r"squad_need=(\d+)", part.get("winter", ""), 0))
        share = f"{100*(wpos+wsq)/wall:.0f} % (positional+squad, may overlap)" if wall else "n/a"
        print(f"| {s} | {sum(perm.values())} | {perm['summer']} | {perm['winter']} | {fa} | {quick} | {wsel} / {wall} | {share} |")


def population(path):
    rows = load(path)
    print(f"\n#### {path.split('/')[-1]}\n")
    print("| season | in-season change | rollover: opening | + newgens | + registry | - retired | - other | closing | reconciles |")
    print("|---|---|---|---|---|---|---|---|---|")
    for s in sorted(rows):
        r = rows[s]
        if "population_rollover" not in r:
            continue
        a = r["population_rollover"][0]
        i = r.get("population_in_season", [""])[0]
        n = lambda k, t: int(num(k + r"=(\d+)", t, 0))
        print(f"| {s} | {n('closing', i) - n('opening', i):+d} | {n('opening', a)} | {n(r'\+newgens', a)} | {n(r'\+promoted_from_registry', a)} | {n(r'-retired', a)} | {n(r'-other_removed', a)} | {n('closing', a)} | {'true' in a} |")


if __name__ == "__main__":
    kind, files = sys.argv[1], sys.argv[2:]
    for f in files:
        {"economy": economy, "market": market, "population": population}[kind](f)
