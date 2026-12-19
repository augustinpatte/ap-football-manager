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

seed="${APFM_REPLAY_SEED:-7}"
days="${APFM_REPLAY_DAYS:-30}"

for kind in extra-time penalties; do
  replay="$out/$kind.json"
  echo "== generating a real $kind replay (seed $seed)"
  cargo run --locked --release --manifest-path src-tauri/Cargo.toml -p season-harness \
    --example export_career_replay -- "$replay" "$seed" "$days" "$kind"
  [ -s "$replay" ] || { echo "the exporter wrote no replay for $kind" >&2; exit 1; }
  echo "== viewer suites on the $kind replay"
  APFM_REAL_REPLAY="$replay" APFM_REQUIRE_REAL_REPLAY=1 \
    npm exec --no -- vitest run \
      src/components/match/replayConsistency.real.test.ts \
      src/components/match/replayDerived.real.test.ts
done
echo "real-replay gate: both replays passed"
