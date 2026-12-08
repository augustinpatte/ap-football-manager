#!/usr/bin/env python3
"""GAMEPLAY9 A2: aggregate the STRATBUY / STRATCLUB lines of measure_strategy_recruitment.

Usage: analyse_strategy.py LOG [LOG ...]   (standard library only)

The unit of repetition is the club (the same clubs recur across seeds and seasons), so every
interval is a cluster bootstrap that resamples clubs, not purchases.

Definitions fixed before any evaluation-set run:
  * youth-built      = club-season whose youth_focus is in the top third of its seed-season
  * least youth-built = bottom third
  * young            = signing aged 22 or younger
"""
import random
import statistics
import sys
from collections import defaultdict

BOOT = 2000


def read(paths):
    buys, clubs = [], []
    for path in paths:
        for line in open(path, encoding="utf-8", errors="replace"):
            if not line.startswith(("STRATBUY|", "STRATCLUB|")):
                continue
            f = line.rstrip("\n").split("|")
            if f[1] == "seed":
                continue
            tag = path.split("/")[-1]
            if f[0] == "STRATBUY":
                buys.append(dict(run=tag, seed=int(f[1]), season=int(f[2]), day=int(f[3]), window=f[4], club=f[5],
                                 youth=float(f[6]), means=f[7], ambition=f[8], rep=int(f[9]), age=int(f[10]),
                                 ovr=int(f[11]), pot=int(f[12]), fee=int(f[13]), value=int(f[14]),
                                 rank=int(f[15]), gsize=int(f[16]), room=int(f[17])))
            else:
                clubs.append(dict(run=tag, seed=int(f[1]), season=int(f[2]), club=f[3], youth=float(f[4]),
                                  means=f[5], ambition=f[6], rep=int(f[7]), seniors=int(f[8]), loans=int(f[9])))
    return buys, clubs


def terciles(clubs):
    """club-season -> 'high' / 'mid' / 'low' by youth_focus within its seed-season."""
    groups = defaultdict(list)
    for c in clubs:
        groups[(c["run"], c["seed"], c["season"])].append(c)
    label = {}
    for key, members in groups.items():
        ordered = sorted(m["youth"] for m in members)
        lo, hi = ordered[len(ordered) // 3], ordered[(len(ordered) * 2) // 3]
        for m in members:
            label[(key, m["club"])] = "low" if m["youth"] <= lo else "high" if m["youth"] >= hi else "mid"
    return label


def gap(buys, label, stat, ids):
    """stat(buys of a group) for high minus low, over the clubs in `ids` (a multiset of club ids)."""
    by = {"high": [], "low": []}
    for club, entries in ids:
        for b in entries:
            g = label.get(((b["run"], b["seed"], b["season"]), club))
            if g in by:
                by[g].append(b)
    if not by["high"] or not by["low"]:
        return None
    return stat(by["high"]) - stat(by["low"])


def young_share(rows):
    return sum(1 for r in rows if r["age"] <= 22) / len(rows)


def mean_age(rows):
    return statistics.fmean(r["age"] for r in rows)


def boot(buys, label, stat):
    per_club = defaultdict(list)
    for b in buys:
        per_club[b["club"]].append(b)
    clubs = list(per_club.items())
    point = gap(buys, label, stat, clubs)
    rng = random.Random(20261201)
    draws = []
    for _ in range(BOOT):
        sample = [clubs[rng.randrange(len(clubs))] for _ in clubs]
        value = gap(buys, label, stat, sample)
        if value is not None:
            draws.append(value)
    draws.sort()
    return point, draws[int(0.025 * len(draws))], draws[int(0.975 * len(draws))]


def describe(name, rows):
    if not rows:
        print(f"  {name:<22} (no signings)")
        return
    ages = [r["age"] for r in rows]
    print(f"  {name:<22} n={len(rows):>5}  young(<=22)={young_share(rows):5.1%}  mean age={statistics.fmean(ages):5.2f} "
          f"median={statistics.median(ages):4.1f}  mean gap(pot-ovr)={statistics.fmean(r['pot'] - r['ovr'] for r in rows):5.2f}  "
          f"fee/value={sum(r['fee'] for r in rows) / max(1, sum(r['value'] for r in rows)):5.2f}")


def read_deals(paths):
    deals = []
    for path in paths:
        for line in open(path, encoding="utf-8", errors="replace"):
            if not line.startswith("STRATDEAL|"):
                continue
            f = line.rstrip("\n").split("|")
            if f[1] == "seed":
                continue
            deals.append(dict(run=path.split("/")[-1], seed=int(f[1]), season=int(f[2]), club=f[3], youth=float(f[4]),
                              age=int(f[5]), gap=int(f[6]), pool=int(f[7]), pool_young=int(f[8]),
                              shortlist=int(f[9]), shortlist_young=int(f[10])))
    return deals


def report_pools(paths, label):
    """Where a youth-minded club's preference can and cannot act: the pool it weighed."""
    deals = read_deals(paths)
    if not deals:
        return
    print("\nPool each buyer weighed (completed purchases with the market's deal log on):")
    for g in ("high", "mid", "low"):
        rows = [d for d in deals if label.get(((d["run"], d["seed"], d["season"]), d["club"])) == g]
        if not rows:
            continue
        chosen_young = [d for d in rows if d["age"] <= 22 and d["gap"] >= 8]
        with_choice = [d for d in rows if d["pool_young"] > 0]
        print(f"  {g:<5} deals={len(rows):>5}  mean pool={statistics.fmean(d['pool'] for d in rows):4.1f}  "
              f"young prospects in pool={statistics.fmean(d['pool_young'] for d in rows):4.2f} "
              f"({sum(d['pool_young'] for d in rows) / max(1, sum(d['pool'] for d in rows)):5.1%} of pool)  "
              f"in shortlist={sum(d['shortlist_young'] for d in rows) / max(1, sum(d['shortlist'] for d in rows)):5.1%}  "
              f"deals with >=1 young in pool={len(with_choice) / len(rows):5.1%}  "
              f"chosen young prospect={len(chosen_young) / len(rows):5.1%}  "
              f"(when pool had one: {sum(1 for d in with_choice if d['age'] <= 22 and d['gap'] >= 8) / max(1, len(with_choice)):5.1%})")


def main(paths):
    buys, clubs = read(paths)
    label = terciles(clubs)
    print(f"signings {len(buys)}  club-seasons {len(clubs)}  clubs {len({c['club'] for c in clubs})}  "
          f"seeds {sorted({c['seed'] for c in clubs})}")
    group_of = lambda b: label.get(((b["run"], b["seed"], b["season"]), b["club"]))
    print("\nBy youth tercile (pooled signings):")
    for g in ("high", "mid", "low"):
        rows = [b for b in buys if group_of(b) == g]
        n_clubs = sum(1 for k, v in label.items() if v == g)
        describe(f"{g} youth-built", rows)
        print(f"{'':<24} club-seasons={n_clubs}  signings/club-season={len(rows) / max(1, n_clubs):.2f}  "
              f"loans/club-season={statistics.fmean([c['loans'] for c in clubs if label[((c['run'], c['seed'], c['season']), c['club'])] == g] or [0]):.2f}")
    print("\nEffect (high minus low), cluster bootstrap over clubs, 95% interval:")
    for name, stat in (("young share", young_share), ("mean age", mean_age)):
        p, lo, hi = boot(buys, label, stat)
        print(f"  {name:<12} {p:+.4f}  [{lo:+.4f}, {hi:+.4f}]")
    print("\nStratified young-share gap (high minus low), point estimate:")
    for title, keep in (("summer window", lambda b: b["window"] == "Summer"), ("winter window", lambda b: b["window"] == "Winter"),
                        ("room-making day", lambda b: b["room"] == 1), ("ordinary day", lambda b: b["room"] == 0),
                        ("wealthy", lambda b: b["means"] == "wealthy"), ("comfortable", lambda b: b["means"] == "comfortable"),
                        ("constrained", lambda b: b["means"] == "constrained"), ("starter (rank<=2)", lambda b: b["rank"] <= 2),
                        ("depth (rank>2)", lambda b: b["rank"] > 2)):
        rows = [b for b in buys if keep(b)]
        hi = [b for b in rows if group_of(b) == "high"]
        lo = [b for b in rows if group_of(b) == "low"]
        if hi and lo:
            print(f"  {title:<18} high n={len(hi):>4} {young_share(hi):5.1%}   low n={len(lo):>4} {young_share(lo):5.1%}   gap {young_share(hi) - young_share(lo):+.3f}")
    # Club-level view: each club-season with signings counts once.
    print("\nClub-level young share (clubs with >=1 signing, each club-season once):")
    per = defaultdict(list)
    for b in buys:
        per[(b["run"], b["seed"], b["season"], b["club"])].append(b)
    for g in ("high", "low"):
        vals = [young_share(rows) for key, rows in per.items() if label.get(((key[0], key[1], key[2]), key[3])) == g]
        print(f"  {g:<5} club-seasons with signings={len(vals):>4}  mean of club shares={statistics.fmean(vals) if vals else float('nan'):.3f}")
    print("\nAll signings:")
    describe("all", buys)
    report_pools(paths, label)
    print("\nBy window / room-making:")
    for title, keep in (("summer", lambda b: b["window"] == "Summer"), ("winter", lambda b: b["window"] == "Winter"),
                        ("room-making day", lambda b: b["room"] == 1), ("ordinary day", lambda b: b["room"] == 0)):
        describe(title, [b for b in buys if keep(b)])


if __name__ == "__main__":
    main(sys.argv[1:])
