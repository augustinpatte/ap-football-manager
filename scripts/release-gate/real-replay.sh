#!/usr/bin/env bash
# Release gate: the replay viewer's real-data suites against REAL engine output, never skipped.
#
#   scripts/release-gate/real-replay.sh
#
# `npm test` skips src/components/match/*.real.test.ts when no replay is supplied. This gate
# generates replays with the pinned private engine from a generated career (no owner data, no FM24
# data), one that goes to extra time and one decided on penalties, and runs the suites on each with
# APFM_REQUIRE_REAL_REPLAY=1 so an absent or unreadable replay is a failure, not a skipped suite.
# It needs the private engine (the same access the backend CI job has) and a Rust toolchain.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
out="$(mktemp -d "${TMPDIR:-/tmp}/apfm-real-replay.XXXXXX")"
trap 'rm -rf "$out"' EXIT

days="${APFM_REPLAY_DAYS:-60}"
seeds="${APFM_REPLAY_SEEDS:-7 1 2 3 4 5 6 8 9 10 11 12}"

# A tie only reaches extra time, and then a shootout, on some careers: the exporter searches one
# career for it and writes nothing when it finds none, so the next seed is tried. The gate fails
# only when no seed gives the replay it needs.
for kind in extra-time penalties; do
  replay="$out/$kind.json"
  found=0
  for seed in $seeds; do
    echo "== generating a real $kind replay (seed $seed, $days days)"
    if cargo run --locked --release --manifest-path src-tauri/Cargo.toml -p season-harness \
      --example export_career_replay -- "$replay" "$seed" "$days" "$kind"; then
      found=1
      break
    fi
  done
  [ "$found" -eq 1 ] && [ -s "$replay" ] || { echo "no seed gave a real $kind replay: the gate fails" >&2; exit 1; }
  echo "== viewer suites on the $kind replay"
  APFM_REAL_REPLAY="$replay" APFM_REQUIRE_REAL_REPLAY=1 \
    npm exec --no -- vitest run \
      src/components/match/replayConsistency.real.test.ts \
      src/components/match/replayDerived.real.test.ts \
      src/components/match/replayView.real.test.ts
done
echo "real-replay gate: both replays passed"
