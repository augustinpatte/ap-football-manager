#!/usr/bin/env python3
"""BETA13/RELEASE14: the acceptance verdicts of one or more long_career_study logs, from the C10| lines.

usage: final_checks.py <log.stdout> [more.stdout ...]
One row per log: seasons played, harness invariants and lifecycle verdicts, C10_VIOLATION lines,
reloads identical in content and order, registration (clubs over the senior limit by registration or
by commitments, any season), population flows that reconcile, cash identity complete and equal to the
journal, and, for each continental competition, the editions that started and the ones completed with a champion
(an edition counts when its `euro_event` shows stage Completed with a champion).
"""
import re
import sys
from collections import defaultdict


def verdict(path):
    seasons, violations = set(), 0
    persistence = []
    over = 0
    pop_ok = pop_all = 0
    identity_ok = identity_all = 0
    started = defaultdict(bool)
    completed = {}
    refused = set()
    verdict_line = ""
    perf = []
    for line in open(path):
        if "C10_VIOLATION" in line:
            violations += 1
        if not line.startswith("C10|"):
            continue
        parts = line.rstrip("\n").split("|", 4)
        if len(parts) < 5:
            continue
        kind, season, body = parts[2], parts[3], parts[4]
        if kind == "economy":
            seasons.add(season)
            identity_all += 1
            identity_ok += "identity_complete=true" in body and "cash_change_equals_journal=true" in body
        elif kind == "persistence" and "stage=season-end" in body:
            persistence.append("identical=true" in body and "competition_order_changed=false" in body)
        elif kind == "registration":
            over += sum(int(n) for n in re.findall(r"clubs_over_by_(?:registration|commitments)=(\d+)", body))
        elif kind.startswith("population"):
            pop_all += 1
            pop_ok += "reconciles=true" in body
        elif kind == "euro_event":
            m = re.search(r"comp=(eu-\w+) season_field=(\d+) fixtures=(\d+) stage=(\w+) champion=(\S+)", body)
            if m:
                name, field, fixtures, stage, champion = m.groups()
                started[(name, field)] |= int(fixtures) > 0
                if stage == "Completed" and champion.startswith("Some"):
                    completed[(name, field)] = True
                if "draw_error=None" not in body:
                    refused.add((name, field))
        elif kind == "verdict":
            verdict_line = body
        elif kind == "perf":
            perf.append(body)
    return {
        "seasons": len(seasons),
        "violations": violations,
        "verdict": verdict_line,
        "reloads": f"{sum(persistence)}/{len(persistence)}",
        "over_limit_clubs": over,
        "population": f"{pop_ok}/{pop_all}",
        "cash_identity": f"{identity_ok}/{identity_all}",
        "euro": {
            name: f"{sum(1 for (n, f) in started if n == name and completed.get((n, f)))}/"
            f"{sum(1 for (n, f) in started if n == name)}"
            for name in sorted({n for n, _ in started})
        },
        "refused_draws": len(refused),
    }


for path in sys.argv[1:]:
    v = verdict(path)
    print(f"{path.split('/')[-1]}: seasons={v['seasons']} violations={v['violations']} [{v['verdict']}] "
          f"reloads identical={v['reloads']} over-limit clubs={v['over_limit_clubs']} population reconciles={v['population']} "
          f"cash identity={v['cash_identity']} continental editions completed with a champion/started={v['euro']} editions whose draw was ever refused={v['refused_draws']}")
