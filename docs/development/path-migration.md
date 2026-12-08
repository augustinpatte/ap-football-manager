# Path migration map

Every project-owned file the repository reorganisation (commit `fcbd5d1d`) moved or renamed, old path to new path. Nothing was deleted: the reports keep their content, gain a one-line banner saying where they came from, and keep the commit identifiers, results and commands they were written with. Git follows the moves (`git log --follow <new path>`).

Old report names carried the internal name of the development mission that wrote them. The new names describe the subject. **Where an archived report names a command, a file or a binary by its old name, the old name is what produced the result it records:** the tables below translate it.

## Reports (133 files)

`docs/validation/` holds the accepted December 2026 line (current evidence); `docs/systems/` holds three feature references that code comments still cite; `docs/archive/` holds everything earlier, grouped by phase. See [the archive index](../archive/README.md).

| Old path | New path | First committed | Title |
|---|---|---|---|
| `docs/APFM_DEADLINE_DAY_VALIDATION.md` | [`docs/archive/2026-10-market/deadline-day-validation.md`](../archive/2026-10-market/deadline-day-validation.md) | 2026-10-29 | AP Football Manager — validation du mercato et du jour de clôture (mission 10) |
| `docs/APFM_ECONOMY_BALANCE_REPORT.md` | [`docs/archive/2026-10-market/economy-balance-report.md`](../archive/2026-10-market/economy-balance-report.md) | 2026-10-29 | AP Football Manager — équilibrage économique et mercato (mission 12) |
| `docs/APFM_MARKET_FINAL_VALIDATION.md` | [`docs/archive/2026-10-market/market-final-validation.md`](../archive/2026-10-market/market-final-validation.md) | 2026-10-29 | AP Football Manager — validation finale du mercato et des finances (mission 12) |
| `docs/APFM_TRANSFER_REALISM_REPORT.md` | [`docs/archive/2026-10-market/transfer-realism-report.md`](../archive/2026-10-market/transfer-realism-report.md) | 2026-10-29 | AP Football Manager — mercato réaliste (mission 10) |
| `APFM_DELEGATION_REPORT.md` | [`docs/archive/2026-10-mission-9/delegation-and-assistant.md`](../archive/2026-10-mission-9/delegation-and-assistant.md) | 2026-10-28 | APFM — Délégation et adjoint (mission 9) |
| `APFM_STAFF_SYSTEM.md` | [`docs/archive/2026-10-mission-9/staff-system.md`](../archive/2026-10-mission-9/staff-system.md) | 2026-10-28 | APFM — Système de staff (mission 9) |
| `APFM_TRAINING_VALIDATION.md` | [`docs/archive/2026-10-mission-9/training-validation.md`](../archive/2026-10-mission-9/training-validation.md) | 2026-10-28 | APFM — Validation staff / entraînement / progression (mission 9) |
| `docs/APFM_ALPHA_RELEASE_CANDIDATE.md` | [`docs/archive/2026-11-alpha/alpha-release-candidate.md`](../archive/2026-11-alpha/alpha-release-candidate.md) | 2026-11-19 | AP Football Manager — alpha release candidate |
| `docs/APFM_FINAL_ALPHA_ACCEPTANCE.md` | [`docs/archive/2026-11-alpha/final-alpha-acceptance.md`](../archive/2026-11-alpha/final-alpha-acceptance.md) | 2026-11-20 | AP Football Manager — final alpha acceptance (mission 5/5) |
| `docs/APFM_FINAL_HARDENING.md` | [`docs/archive/2026-11-alpha/final-functional-hardening.md`](../archive/2026-11-alpha/final-functional-hardening.md) | 2026-11-19 | APFM final functional hardening |
| `docs/APFM_UX1_PLAYTEST_FIXES.md` | [`docs/archive/2026-11-alpha/first-gui-playtest-fixes.md`](../archive/2026-11-alpha/first-gui-playtest-fixes.md) | 2026-11-21 | APFM UX1: fixes from the first GUI playtest |
| `docs/APFM_ALPHA6_GAMEPLAY_RELIABILITY_AUDIT.md` | [`docs/archive/2026-11-alpha/gameplay-reliability-audit.md`](../archive/2026-11-alpha/gameplay-reliability-audit.md) | 2026-11-24 | ALPHA6 — Native gameplay reliability, transfer integrity, UI corrections and alpha audit |
| `docs/APFM_INTEGRATED_CAREER_MISSION1.md` | [`docs/archive/2026-11-alpha/integrated-career.md`](../archive/2026-11-alpha/integrated-career.md) | 2026-11-20 | Mission 1/5 — integrated playable career (2026-11-20) |
| `docs/APFM_ALPHA6_2_MATCH_UI_AND_SIMULATION_AUDIT.md` | [`docs/archive/2026-11-alpha/match-ui-and-simulation-audit.md`](../archive/2026-11-alpha/match-ui-and-simulation-audit.md) | 2026-11-25 | ALPHA6.2 — M12 tactical interface, simulation reports and frontend state consistency |
| `docs/APFM_MISSION4_PERFORMANCE_AND_AI_STABILITY.md` | [`docs/archive/2026-11-alpha/performance-and-ai-stability.md`](../archive/2026-11-alpha/performance-and-ai-stability.md) | 2026-11-20 | Mission 4/5 — performance, career scaling and AI stability (2026-11-20) |
| `docs/APFM_PLAYABLE_BUILD.md` | [`docs/archive/2026-11-alpha/playable-build.md`](../archive/2026-11-alpha/playable-build.md) | 2026-11-19 | AP Football Manager — playable build |
| `docs/APFM_PLAYABLE_CAREER_GAP_MATRIX.md` | [`docs/archive/2026-11-alpha/playable-career-gap-matrix.md`](../archive/2026-11-alpha/playable-career-gap-matrix.md) | 2026-11-09 | APFM playable-career gap matrix |
| `docs/APFM_PLAYABLE_CAREER_IMPLEMENTATION_PLAN.md` | [`docs/archive/2026-11-alpha/playable-career-implementation-plan.md`](../archive/2026-11-alpha/playable-career-implementation-plan.md) | 2026-11-09 | APFM playable-career implementation plan |
| `docs/APFM_PLAYABLE_CAREER_IMPLEMENTATION_REPORT.md` | [`docs/archive/2026-11-alpha/playable-career-implementation-report.md`](../archive/2026-11-alpha/playable-career-implementation-report.md) | 2026-11-09 | APFM playable-career implementation report |
| `docs/APFM_ALPHA6_1_RELIABILITY_CLOSURE.md` | [`docs/archive/2026-11-alpha/reliability-closure.md`](../archive/2026-11-alpha/reliability-closure.md) | 2026-11-25 | ALPHA6.1 — Reliability closure |
| `docs/APFM_SCOUTING_INFORMATION_INTEGRITY.md` | [`docs/archive/2026-11-alpha/scouting-information-integrity.md`](../archive/2026-11-alpha/scouting-information-integrity.md) | 2026-11-20 | Mission 2/5 — scouting information integrity (2026-11-20) |
| `docs/APFM_AUDIT_CORRECTIONS.md` | [`docs/archive/2026-11-alpha/source-audit-corrections.md`](../archive/2026-11-alpha/source-audit-corrections.md) | 2026-11-20 | Targeted source-audit corrections (2026-11-20) |
| `docs/APFM_YOUTH_ACADEMY_DECISIONS.md` | [`docs/archive/2026-11-alpha/youth-academy-and-decision-quality.md`](../archive/2026-11-alpha/youth-academy-and-decision-quality.md) | 2026-11-20 | Mission 3/5 — youth academy and manager decision quality (2026-11-20) |
| `docs/APFM_REALISM3B_ACTIVE_VALUATION_AUDIT.md` | [`docs/archive/2026-11-continental-and-market/active-valuation-audit.md`](../archive/2026-11-continental-and-market/active-valuation-audit.md) | 2026-11-23 | APFM REALISM3B — active-player valuation continuity |
| `docs/APFM_EUROPE4_CONTINENTAL_ENGINE_AUDIT.md` | [`docs/archive/2026-11-continental-and-market/continental-engine-audit.md`](../archive/2026-11-continental-and-market/continental-engine-audit.md) | 2026-11-23 | APFM EUROPE4 — Modern European club competition engine (2026/27 league-phase architecture) |
| `docs/APFM_INTEGRATION5_FM2027_EUROPE_AUDIT.md` | [`docs/archive/2026-11-continental-and-market/european-competitions-integration-audit.md`](../archive/2026-11-continental-and-market/european-competitions-integration-audit.md) | 2026-11-24 | APFM INTEGRATION5 — Real FM 2026/27 European competitions: the integration audit |
| `docs/APFM_REALISM3_MARKET_AND_CALENDAR_AUDIT.md` | [`docs/archive/2026-11-continental-and-market/market-and-calendar-audit.md`](../archive/2026-11-continental-and-market/market-and-calendar-audit.md) | 2026-11-22 | APFM REALISM3 — market economy, AI transfer realism and domestic fixture calendars |
| `docs/APFM_RELEASE20_OWNER_GUIDE.md` | [`docs/archive/2026-12-release/release-20-owner-guide.md`](../archive/2026-12-release/release-20-owner-guide.md) | 2026-12-07 | Owner guide — AP Football Manager release 20 (local, private) |
| `docs/APFM_CODEX_HANDOFF.md` | [`docs/archive/handoffs/development-handoff-2026-10-29.md`](../archive/handoffs/development-handoff-2026-10-29.md) | 2026-10-29 | AP Football Manager — document de passation (Codex) |
| `docs/APFM_CLAUDE_TAKEOVER_AUDIT.md` | [`docs/archive/handoffs/repository-takeover-audit-2026-11-09.md`](../archive/handoffs/repository-takeover-audit-2026-11-09.md) | 2026-11-09 | APFM takeover audit (Claude), 9 November 2026 |
| `docs/APFM_I1_ACCEPTANCE.md` | [`docs/archive/integration/i1-acceptance.md`](../archive/integration/i1-acceptance.md) | 2026-11-11 | APFM I1: acceptance |
| `docs/APFM_I1_P5_D7B2_INTEGRATION.md` | [`docs/archive/integration/i1-p5-d7b2-integration.md`](../archive/integration/i1-p5-d7b2-integration.md) | 2026-11-11 | APFM I1: integrating P5 and D7B2 |
| `docs/APFM_I2_1_TRANSFER_INTEGRITY.md` | [`docs/archive/integration/i2-1-transfer-integrity.md`](../archive/integration/i2-1-transfer-integrity.md) | 2026-11-12 | APFM I2.1: transfer integrity |
| `docs/APFM_I2_1_VALIDATION.md` | [`docs/archive/integration/i2-1-validation.md`](../archive/integration/i2-1-validation.md) | 2026-11-12 | APFM I2.1: validation |
| `docs/APFM_I2_2_GLOBAL_MARKET_UX.md` | [`docs/archive/integration/i2-2-global-market-ux.md`](../archive/integration/i2-2-global-market-ux.md) | 2026-11-12 | APFM I2.2: Global Market UX |
| `docs/APFM_I2_2_VALIDATION.md` | [`docs/archive/integration/i2-2-validation.md`](../archive/integration/i2-2-validation.md) | 2026-11-12 | APFM I2.2: validation |
| `docs/APFM_I2_INTEGRATION.md` | [`docs/archive/integration/i2-integration.md`](../archive/integration/i2-integration.md) | 2026-11-12 | APFM I2: P6 + P6.1 + D7B3 integration |
| `docs/APFM_I2_VALIDATION.md` | [`docs/archive/integration/i2-validation.md`](../archive/integration/i2-validation.md) | 2026-11-12 | APFM I2: validation |
| `docs/APFM_I3_INTEGRATION.md` | [`docs/archive/integration/i3-integration.md`](../archive/integration/i3-integration.md) | 2026-11-13 | APFM I3: integration |
| `docs/APFM_I3_VALIDATION.md` | [`docs/archive/integration/i3-validation.md`](../archive/integration/i3-validation.md) | 2026-11-13 | APFM I3: validation |
| `docs/APFM_I4_INTEGRATION.md` | [`docs/archive/integration/i4-integration.md`](../archive/integration/i4-integration.md) | 2026-11-16 | APFM I4 integration |
| `docs/APFM_I4A_STRATEGIC_AI.md` | [`docs/archive/integration/i4a-strategic-club-ai.md`](../archive/integration/i4a-strategic-club-ai.md) | 2026-11-16 | APFM I4A: strategic club AI |
| `docs/APFM_I4A_VALIDATION.md` | [`docs/archive/integration/i4a-validation.md`](../archive/integration/i4a-validation.md) | 2026-11-16 | APFM I4A: validation |
| `docs/APFM_I4B_VALIDATION.md` | [`docs/archive/integration/i4b-validation.md`](../archive/integration/i4b-validation.md) | 2026-11-16 | I4B — Validation |
| `docs/APFM_I4B_WORLD_COMPETITIONS.md` | [`docs/archive/integration/i4b-world-and-competition-intelligence.md`](../archive/integration/i4b-world-and-competition-intelligence.md) | 2026-11-16 | I4B — World and competition intelligence |
| `docs/APFM_I5_I9_INTEGRATION.md` | [`docs/archive/integration/i5-i9-integration.md`](../archive/integration/i5-i9-integration.md) | 2026-11-19 | APFM I5 + I9 integration and validation |
| `docs/APFM_I5_TACTICAL_INTELLIGENCE.md` | [`docs/archive/integration/i5-tactical-intelligence.md`](../archive/integration/i5-tactical-intelligence.md) | 2026-11-18 | APFM I5: tactical intelligence |
| `docs/APFM_I5_VALIDATION.md` | [`docs/archive/integration/i5-validation.md`](../archive/integration/i5-validation.md) | 2026-11-18 | APFM I5: validation and limits |
| `docs/APFM_I6_2D_MATCH_EXPERIENCE.md` | [`docs/archive/integration/i6-2d-match-experience.md`](../archive/integration/i6-2d-match-experience.md) | 2026-11-19 | APFM I6: the 2D match experience |
| `docs/APFM_I6_I7_INTEGRATION.md` | [`docs/archive/integration/i6-i7-integration.md`](../archive/integration/i6-i7-integration.md) | 2026-11-19 | APFM I6 + I7 integration |
| `docs/APFM_I6_VALIDATION.md` | [`docs/archive/integration/i6-validation.md`](../archive/integration/i6-validation.md) | 2026-11-19 | APFM I6: validation |
| `docs/APFM_I7_SCOUTING_YOUTH.md` | [`docs/archive/integration/i7-scouting-and-youth.md`](../archive/integration/i7-scouting-and-youth.md) | 2026-11-19 | APFM I7 — scouting and youth development |
| `docs/APFM_I7_VALIDATION.md` | [`docs/archive/integration/i7-validation.md`](../archive/integration/i7-validation.md) | 2026-11-19 | APFM I7 — validation |
| `docs/APFM_I9_STAFF_DELEGATION_TRAINING.md` | [`docs/archive/integration/i9-staff-delegation-and-training.md`](../archive/integration/i9-staff-delegation-and-training.md) | 2026-11-17 | APFM I9: staff, delegation and training |
| `docs/APFM_I9_VALIDATION.md` | [`docs/archive/integration/i9-validation.md`](../archive/integration/i9-validation.md) | 2026-11-17 | APFM I9 validation |
| `docs/APFM_P25_VALIDATION_REPORT.md` | [`docs/archive/p-series/p2-5-validation.md`](../archive/p-series/p2-5-validation.md) | 2026-11-10 | APFM P2.5 validation report |
| `docs/APFM_P3_MANAGEMENT_UX_REPORT.md` | [`docs/archive/p-series/p3-management-ux.md`](../archive/p-series/p3-management-ux.md) | 2026-11-10 | APFM P3 management UX report |
| `docs/APFM_P45_VALIDATION_AND_FIXES.md` | [`docs/archive/p-series/p4-5-validation-and-fixes.md`](../archive/p-series/p4-5-validation-and-fixes.md) | 2026-11-10 | APFM P4.5: strategic AI validation and defect closure |
| `docs/APFM_P46_INTEGRATION_AND_PERSISTENCE.md` | [`docs/archive/p-series/p4-6-integration-and-persistence.md`](../archive/p-series/p4-6-integration-and-persistence.md) | 2026-11-10 | APFM P4.6: D6 integration and job-offer persistence |
| `docs/APFM_P47_LONG_CAREER_VALIDATION.md` | [`docs/archive/p-series/p4-7-long-career-validation.md`](../archive/p-series/p4-7-long-career-validation.md) | 2026-11-11 | APFM P4.7: long-career validation |
| `docs/APFM_P47_STRATEGIC_AI_COMPLETION.md` | [`docs/archive/p-series/p4-7-strategic-ai-completion.md`](../archive/p-series/p4-7-strategic-ai-completion.md) | 2026-11-11 | APFM P4.7: strategic AI completion |
| `docs/APFM_P4_IMPLEMENTATION_REPORT.md` | [`docs/archive/p-series/p4-implementation.md`](../archive/p-series/p4-implementation.md) | 2026-11-10 | APFM P4 implementation report: strategic football intelligence |
| `docs/APFM_P4_INTEGRATION_BASELINE.md` | [`docs/archive/p-series/p4-integration-baseline.md`](../archive/p-series/p4-integration-baseline.md) | 2026-11-10 | APFM P4 integration baseline |
| `docs/APFM_P4_LONG_CAREER_VALIDATION.md` | [`docs/archive/p-series/p4-long-career-validation.md`](../archive/p-series/p4-long-career-validation.md) | 2026-11-10 | APFM P4 long-career validation |
| `docs/APFM_P4_STRATEGIC_ARCHITECTURE.md` | [`docs/archive/p-series/p4-strategic-architecture.md`](../archive/p-series/p4-strategic-architecture.md) | 2026-11-10 | APFM P4 strategic architecture |
| `docs/APFM_P5_MATCH_REALISM_AND_FINAL_AI.md` | [`docs/archive/p-series/p5-match-realism-and-final-ai.md`](../archive/p-series/p5-match-realism-and-final-ai.md) | 2026-11-11 | APFM P5: final sporting AI and match realism |
| `docs/APFM_P5_VALIDATION.md` | [`docs/archive/p-series/p5-validation.md`](../archive/p-series/p5-validation.md) | 2026-11-11 | APFM P5: validation |
| `docs/APFM_P6_1_TACTICAL_ALIGNMENT.md` | [`docs/archive/p-series/p6-1-tactical-alignment.md`](../archive/p-series/p6-1-tactical-alignment.md) | 2026-11-12 | APFM P6.1: tactical intelligence and engine alignment |
| `docs/APFM_P6_1_VALIDATION.md` | [`docs/archive/p-series/p6-1-validation.md`](../archive/p-series/p6-1-validation.md) | 2026-11-12 | APFM P6.1: validation |
| `docs/APFM_P6_FINANCIAL_INTEGRITY.md` | [`docs/archive/p-series/p6-financial-integrity.md`](../archive/p-series/p6-financial-integrity.md) | 2026-11-11 | APFM P6: financial integrity |
| `docs/APFM_P6_MATCH_REALISM.md` | [`docs/archive/p-series/p6-match-realism.md`](../archive/p-series/p6-match-realism.md) | 2026-11-11 | APFM P6: match realism and tactical consequences |
| `docs/APFM_P6_VALIDATION.md` | [`docs/archive/p-series/p6-validation.md`](../archive/p-series/p6-validation.md) | 2026-11-11 | APFM P6: validation |
| `docs/APFM_ASSISTANT_COACH_DELEGATION.md` | [`docs/archive/runs-1-4/assistant-coach-delegation.md`](../archive/runs-1-4/assistant-coach-delegation.md) | 2026-11-02 | APFM — Assistant coach delegation (Run A) |
| `docs/APFM_CONSOLIDATION_RUN1_4.md` | [`docs/archive/runs-1-4/consolidation.md`](../archive/runs-1-4/consolidation.md) | 2026-10-31 | APFM — consolidation of Runs 1, 2, 3 and 4 |
| `docs/APFM_FREE_AGENT_NEGOTIATIONS.md` | [`docs/archive/runs-1-4/free-agent-negotiations.md`](../archive/runs-1-4/free-agent-negotiations.md) | 2026-11-02 | Run C — realistic free-agent negotiations |
| `docs/APFM_PAID_TRANSFER_AUDIT.md` | [`docs/archive/runs-1-4/paid-transfer-audit.md`](../archive/runs-1-4/paid-transfer-audit.md) | 2026-11-02 | APFM — Paid transfer audit (Run E, Part 1) |
| `docs/APFM_PAID_TRANSFER_REALISM.md` | [`docs/archive/runs-1-4/paid-transfer-realism.md`](../archive/runs-1-4/paid-transfer-realism.md) | 2026-11-02 | APFM — Realistic paid transfers and delegated recruitment (Run E) |
| `docs/APFM_RUN3_INTEGRATION_REPORT.md` | [`docs/archive/runs-1-4/run-3-integration.md`](../archive/runs-1-4/run-3-integration.md) | 2026-10-31 | APFM Run 3 — integration of Run 1 (transfers) and Run 2 (tactics) |
| `docs/APFM_RUN4_SEASONS.md` | [`docs/archive/runs-1-4/run-4-season-and-competition-lifecycle.md`](../archive/runs-1-4/run-4-season-and-competition-lifecycle.md) | 2026-10-31 | APFM Run 4 — season and competition lifecycle |
| `docs/APFM_TRANSFERS_RUN1.md` | [`docs/archive/runs-1-4/transfers-contracts-loans-deadline-day.md`](../archive/runs-1-4/transfers-contracts-loans-deadline-day.md) | 2026-10-31 | APFM — Run 1: transfers, contracts, loans, deadline day |
| `docs/APFM_RUN_F1_GAMEPLAY_BUGS.md` | [`docs/archive/runs-f/f1-blocking-gameplay-bugs.md`](../archive/runs-f/f1-blocking-gameplay-bugs.md) | 2026-11-02 | APFM — Run F1: stabilising the blocking bugs seen in play |
| `docs/APFM_RUN_F2_GAMEPLAY.md` | [`docs/archive/runs-f/f2-ratings-negotiations-loans-views.md`](../archive/runs-f/f2-ratings-negotiations-loans-views.md) | 2026-11-02 | Run F2 — ratings, negotiations, loans, M12 match views, delegation audit |
| `docs/APFM_RUN_F3_AUTONOMY.md` | [`docs/archive/runs-f/f3-autonomous-clubs-and-delegation.md`](../archive/runs-f/f3-autonomous-clubs-and-delegation.md) | 2026-11-03 | Run F3 — autonomous clubs, real staff delegation, long-term careers |
| `docs/APFM_RUN_F4_1_FOOTBALL_REALISM.md` | [`docs/archive/runs-f/f4-1-football-realism.md`](../archive/runs-f/f4-1-football-realism.md) | 2026-11-03 | APFM Run F4.1: football realism, balance and interactive-match stabilisation |
| `docs/APFM_F42_CAUSAL_AUDIT.md` | [`docs/archive/runs-f/f4-2-causal-audit.md`](../archive/runs-f/f4-2-causal-audit.md) | 2026-11-03 | APFM F4.2 causal audit: from a ball recovery to a shot |
| `docs/APFM_RUN_F4_2_FOOTBALL_INTELLIGENCE.md` | [`docs/archive/runs-f/f4-2-football-intelligence.md`](../archive/runs-f/f4-2-football-intelligence.md) | 2026-11-03 | APFM Run F4.2: football intelligence, causal tactics and gameplay validation |
| `docs/APFM_RUN_F4_3_FINAL_BALANCE.md` | [`docs/archive/runs-f/f4-3-final-balance.md`](../archive/runs-f/f4-3-final-balance.md) | 2026-11-04 | APFM Run F4.3: final football balance, physical realism and gameplay validation |
| `docs/APFM_RUN_F4_4_STRUCTURAL_VALIDATION.md` | [`docs/archive/runs-f/f4-4-structural-validation.md`](../archive/runs-f/f4-4-structural-validation.md) | 2026-11-04 | APFM Run F4.4: structural football correction, calibration and career validation |
| `docs/APFM_RUN_F4_INTERACTIVE_ENGINE.md` | [`docs/archive/runs-f/f4-interactive-engine.md`](../archive/runs-f/f4-interactive-engine.md) | 2026-11-03 | APFM Run F4 — a stateful, causal, interactive M12 match |
| `docs/APFM_RUN_F5_0_UNIVERSAL_SIMULATION.md` | [`docs/archive/runs-f/f5-0-universal-simulation.md`](../archive/runs-f/f5-0-universal-simulation.md) | 2026-11-04 | APFM Run F5.0 — Universal match simulation, career integrity and storage efficiency |
| `docs/APFM_RUN_F5_1_INTELLIGENT_WORLD.md` | [`docs/archive/runs-f/f5-1-intelligent-world.md`](../archive/runs-f/f5-1-intelligent-world.md) | 2026-11-04 | APFM Run F5.1 — Intelligent world, club economy, generational balance, storage |
| `docs/APFM_RUN_F5_2_FOOTBALL_REALISM_AND_AI.md` | [`docs/archive/runs-f/f5-2-football-realism-and-ai.md`](../archive/runs-f/f5-2-football-realism-and-ai.md) | 2026-11-04 | APFM Run F5.2 — Football realism, succession-aware club AI, long-career validation |
| `docs/APFM_RUN_F5_3_FINANCES_AND_PRESSING.md` | [`docs/archive/runs-f/f5-3-finances-and-pressing.md`](../archive/runs-f/f5-3-finances-and-pressing.md) | 2026-11-05 | APFM Run F5.3 — 30-year club finances and tactical pressing |
| `docs/APFM_RUN_F5_4_2_PERFORMANCE_AND_QUALITY.md` | [`docs/archive/runs-f/f5-4-2-performance-and-quality.md`](../archive/runs-f/f5-4-2-performance-and-quality.md) | 2026-11-07 | F5.4.2 performance and quality investigation |
| `docs/APFM_RUN_F5_4_FINAL_VALIDATION.md` | [`docs/archive/runs-f/f5-4-final-validation.md`](../archive/runs-f/f5-4-final-validation.md) | 2026-11-05 | APFM F5.4.1 final validation |
| `docs/APFM_F55_MARKET_PERFORMANCE.md` | [`docs/archive/runs-f/f5-5-market-performance.md`](../archive/runs-f/f5-5-market-performance.md) | 2026-11-10 | F5.5 squad intelligence and transfer market performance |
| `docs/APFM_D6_WORLD_DATA_AUDIT.md` | [`docs/archive/world-data/d6-world-data-audit.md`](../archive/world-data/d6-world-data-audit.md) | 2026-11-10 | APFM D6 — world data audit |
| `docs/APFM_D6_WORLD_DATA_FIXES.md` | [`docs/archive/world-data/d6-world-data-fixes.md`](../archive/world-data/d6-world-data-fixes.md) | 2026-11-10 | APFM D6 — world data fixes |
| `docs/APFM_D7A_IMPORT_READINESS.md` | [`docs/archive/world-data/d7a-import-readiness.md`](../archive/world-data/d7a-import-readiness.md) | 2026-11-11 | APFM D7A — Import readiness: can the whole FM24 database become a playable world? |
| `docs/APFM_D7A_SOURCE_DISCOVERY.md` | [`docs/archive/world-data/d7a-source-discovery.md`](../archive/world-data/d7a-source-discovery.md) | 2026-11-11 | APFM D7A — Source discovery: the FM24 database on disk |
| `docs/APFM_D7B1_GLOBAL_REGISTRY.md` | [`docs/archive/world-data/d7b1-global-registry.md`](../archive/world-data/d7b1-global-registry.md) | 2026-11-11 | APFM D7B1 — A safe global player registry and recruitment pathway |
| `docs/APFM_D7B1_PERFORMANCE_AND_VALIDATION.md` | [`docs/archive/world-data/d7b1-performance-and-validation.md`](../archive/world-data/d7b1-performance-and-validation.md) | 2026-11-11 | APFM D7B1 — Performance and validation |
| `docs/APFM_D7B2_EXTERNAL_WORLD_INTELLIGENCE.md` | [`docs/archive/world-data/d7b2-external-world-intelligence.md`](../archive/world-data/d7b2-external-world-intelligence.md) | 2026-11-11 | APFM D7B2 — External world intelligence |
| `docs/APFM_D7B2_INTEGRATION_CONTRACT.md` | [`docs/archive/world-data/d7b2-integration-contract.md`](../archive/world-data/d7b2-integration-contract.md) | 2026-11-11 | APFM D7B2 — Integration contract |
| `docs/APFM_D7B2_LONG_CAREER_VALIDATION.md` | [`docs/archive/world-data/d7b2-long-career-validation.md`](../archive/world-data/d7b2-long-career-validation.md) | 2026-11-11 | APFM D7B2 — Long-career validation |
| `docs/APFM_D7B3_GLOBAL_MARKET.md` | [`docs/archive/world-data/d7b3-global-market.md`](../archive/world-data/d7b3-global-market.md) | 2026-11-12 | APFM D7B3 — Global market |
| `docs/APFM_D7B3_LONG_CAREER_VALIDATION.md` | [`docs/archive/world-data/d7b3-long-career-validation.md`](../archive/world-data/d7b3-long-career-validation.md) | 2026-11-12 | APFM D7B3 — Long-career validation |
| `docs/APFM_D7B3_NEGOTIATIONS_AND_UI.md` | [`docs/archive/world-data/d7b3-negotiations-and-ui.md`](../archive/world-data/d7b3-negotiations-and-ui.md) | 2026-11-12 | APFM D7B3 — Negotiations and global market UI |
| `docs/APFM_DATA2_FM2027_INTEGRITY_AUDIT.md` | [`docs/archive/world-data/data2-database-integrity-audit.md`](../archive/world-data/data2-database-integrity-audit.md) | 2026-11-22 | APFM DATA2: FM 2026/27 database integrity, valuations, squads, loans and player histories |
| `docs/APFM_DATA_PROVENANCE.md` | [`docs/systems/data-provenance.md`](../systems/data-provenance.md) | 2026-11-02 | Player database provenance and quality (Run D, part B) |
| `docs/APFM_MATCH_VIEWER.md` | [`docs/systems/match-viewer.md`](../systems/match-viewer.md) | 2026-11-02 | Match viewing: quick simulation, 2D watch, replay (Run D, part A) |
| `docs/APFM_PLAYER_HISTORY_IMPORT.md` | [`docs/systems/player-history-import.md`](../systems/player-history-import.md) | 2026-12-05 | Recorded player careers: the history file |
| `docs/APFM_PLAYTEST12_FINAL_2D_EXPERIENCE_AUDIT.md` | [`docs/validation/2d-experience-audit.md`](../validation/2d-experience-audit.md) | 2026-12-01 | PLAYTEST12 — the 2D experience, audited as far as this environment allows |
| `docs/APFM_RELEASE14_2D_RELEASE_CANDIDATE.md` | [`docs/validation/2d-release-candidate.md`](../validation/2d-release-candidate.md) | 2026-12-02 | RELEASE14 — the 2D release candidate: acceptance, performance, packaging, distribution boundaries, owner guide |
| `docs/APFM_MARKET7_AI_SQUAD_MANAGEMENT_AUDIT.md` | [`docs/validation/ai-squad-management-audit.md`](../validation/ai-squad-management-audit.md) | 2026-11-25 | MARKET7 — AI squad management and transfer capacity |
| `docs/APFM_MARKET7_1_CORRECTIVE_PASS.md` | [`docs/validation/ai-squad-management-corrective-pass.md`](../validation/ai-squad-management-corrective-pass.md) | 2026-11-30 | MARKET7.1 — Corrective pass after the independent MARKET7 audit |
| `docs/APFM_BALANCE19_COMPETITIVE_CALIBRATION.md` | [`docs/validation/competitive-calibration.md`](../validation/competitive-calibration.md) | 2026-12-07 | BALANCE19 — competitive calibration of both match engines |
| `docs/APFM_PLAYTEST16_DELEGATED_SQUAD_AND_MARKET.md` | [`docs/validation/delegated-squad-and-market.md`](../validation/delegated-squad-and-market.md) | 2026-12-05 | PLAYTEST16 — delegated squad management and transfer-market intelligence |
| `docs/APFM_BALANCE11_ECONOMIC_AND_MARKET_EQUILIBRIUM.md` | [`docs/validation/economic-and-market-equilibrium.md`](../validation/economic-and-market-equilibrium.md) | 2026-12-01 | BALANCE11 — long-career measurement, economic attribution, market drift, registration consistency, persistence |
| `docs/APFM_RELEASE20_FINAL_2D_ACCEPTANCE.md` | [`docs/validation/final-2d-acceptance.md`](../validation/final-2d-acceptance.md) | 2026-12-07 | RELEASE20 — final 2D acceptance, delegated-market refinement and owner release |
| `docs/APFM_BETA13_FINAL_2D_HARDENING.md` | [`docs/validation/final-2d-hardening.md`](../validation/final-2d-hardening.md) | 2026-12-02 | BETA13 — final 2D hardening: economic policy, continental reliability, visual coverage, interface and synchronisation |
| `docs/APFM_FINAL15_2D_FINAL_ACCEPTANCE.md` | [`docs/validation/final-corrective-pass-and-2d-acceptance.md`](../validation/final-corrective-pass-and-2d-acceptance.md) | 2026-12-02 | FINAL15 — final corrective pass and 2D release acceptance |
| `docs/APFM_GAMEPLAY9_FINAL_FOOTBALL_REALISM_AUDIT.md` | [`docs/validation/football-realism-audit.md`](../validation/football-realism-audit.md) | 2026-12-01 | GAMEPLAY9 — final football realism: summer and winter market, strategic recruitment, registration lifecycle, calendar, market cost |
| `docs/APFM_CLOSURE21_FINAL_DEFECT_RESOLUTION.md` | [`docs/validation/gameplay-defect-resolution.md`](../validation/gameplay-defect-resolution.md) | 2026-12-07 | CLOSURE21 — final confirmed defects and acceptance closure |
| `docs/APFM_CAREER10_LONG_CAREER_ACCEPTANCE.md` | [`docs/validation/long-career-acceptance.md`](../validation/long-career-acceptance.md) | 2026-12-01 | CAREER10 — long-career acceptance |
| `docs/APFM_MANUAL_GUI_ACCEPTANCE_CHECKLIST.md` | [`docs/validation/manual-gui-acceptance-checklist.md`](../validation/manual-gui-acceptance-checklist.md) | 2026-11-09 | APFM owner acceptance guide (PLAYTEST12) |
| `docs/APFM_MANUAL_SMOKE_TEST.md` | [`docs/validation/manual-smoke-test.md`](../validation/manual-smoke-test.md) | 2026-11-19 | AP Football Manager — manual smoke test (20-30 minutes) |
| `docs/APFM_DATA8_OPENING_REGISTRATION_AUDIT.md` | [`docs/validation/opening-registration-audit.md`](../validation/opening-registration-audit.md) | 2026-12-01 | DATA8 — Opening squad and registration integrity |
| `docs/APFM_DATA17_PLAYER_HISTORY_AND_EUROPE.md` | [`docs/validation/player-history-and-continental-competitions.md`](../validation/player-history-and-continental-competitions.md) | 2026-12-05 | DATA17 — player histories, installed-world integrity and the missing Champions League |
| `docs/APFM_FINAL15_1_REGRESSION_CLOSURE.md` | [`docs/validation/regression-closure.md`](../validation/regression-closure.md) | 2026-12-02 | FINAL15.1 — regression closure |
| `docs/APFM_CALENDAR8_APPENDIX_PER_DIVISION.md` | [`docs/validation/scheduling-audit-per-division-appendix.md`](../validation/scheduling-audit-per-division-appendix.md) | 2026-12-01 | CALENDAR8 appendix — per division and season (3 seeds summed; medians/percentiles are the median of the three seeds' values) |
| `docs/APFM_CALENDAR8_INTELLIGENT_SCHEDULING_AUDIT.md` | [`docs/validation/scheduling-audit.md`](../validation/scheduling-audit.md) | 2026-12-01 | CALENDAR8 — Intelligent domestic and continental scheduling |
| `docs/APFM_REALISM18_FINAL_GAMEPLAY_AND_RELEASE.md` | [`docs/validation/sporting-intelligence-and-release-candidate.md`](../validation/sporting-intelligence-and-release-candidate.md) | 2026-12-07 | REALISM18 — sporting intelligence, competitive realism and the owner release candidate |

## Harness examples and tests (59 files)

Renamed for what they study. Cargo discovers examples and tests by file name, so the command changes with the name: `cargo run --release -p season-harness --example long_career_study` is what was `--example career10`. Reports in `docs/archive/` and `docs/validation/` still show the old command; it is the one that was run.

| Old path | New path |
|---|---|
| `src-tauri/crates/fm24-adapter/examples/data17_install.rs` | `src-tauri/crates/fm24-adapter/examples/install_world.rs` |
| `src-tauri/crates/fm24-adapter/examples/data2_audit.rs` | `src-tauri/crates/fm24-adapter/examples/world_profile_audit.rs` |
| `src-tauri/crates/fm24-adapter/examples/realism3_value_continuity.rs` | `src-tauri/crates/fm24-adapter/examples/registry_value_continuity.rs` |
| `src-tauri/crates/season-harness/examples/apfm_ai_info.rs` | `src-tauri/crates/season-harness/examples/ai_young_player_purchases.rs` |
| `src-tauri/crates/season-harness/examples/apfm_balance.rs` | `src-tauri/crates/season-harness/examples/match_engine_on_fm24_squads.rs` |
| `src-tauri/crates/season-harness/examples/apfm_career_fp.rs` | `src-tauri/crates/season-harness/examples/career_world_fingerprint.rs` |
| `src-tauri/crates/season-harness/examples/apfm_competitions.rs` | `src-tauri/crates/season-harness/examples/career_competition_rules.rs` |
| `src-tauri/crates/season-harness/examples/apfm_cup_probe.rs` | `src-tauri/crates/season-harness/examples/national_cup_probe.rs` |
| `src-tauri/crates/season-harness/examples/apfm_economy.rs` | `src-tauri/crates/season-harness/examples/market_and_finance_by_season.rs` |
| `src-tauri/crates/season-harness/examples/apfm_ff_bench.rs` | `src-tauri/crates/season-harness/examples/fast_forward_bench.rs` |
| `src-tauri/crates/season-harness/examples/apfm_fin.rs` | `src-tauri/crates/season-harness/examples/club_finance_status.rs` |
| `src-tauri/crates/season-harness/examples/apfm_payload.rs` | `src-tauri/crates/season-harness/examples/ui_state_payload_size.rs` |
| `src-tauri/crates/season-harness/examples/apfm_perf.rs` | `src-tauri/crates/season-harness/examples/daily_cost_profile.rs` |
| `src-tauri/crates/season-harness/examples/apfm_probe.rs` | `src-tauri/crates/season-harness/examples/fm24_career_probe.rs` |
| `src-tauri/crates/season-harness/examples/apfm_realday.rs` | `src-tauri/crates/season-harness/examples/daily_turn_cost_by_stage.rs` |
| `src-tauri/crates/season-harness/examples/apfm_replay_state.rs` | `src-tauri/crates/season-harness/examples/saved_career_day_timing.rs` |
| `src-tauri/crates/season-harness/examples/apfm_season.rs` | `src-tauri/crates/season-harness/examples/fm24_season_scenarios.rs` |
| `src-tauri/crates/season-harness/examples/balance19_freeagents.rs` | `src-tauri/crates/season-harness/examples/delegated_free_agent_signings.rs` |
| `src-tauri/crates/season-harness/examples/career10.rs` | `src-tauri/crates/season-harness/examples/long_career_study.rs` |
| `src-tauri/crates/season-harness/examples/data17_europe.rs` | `src-tauri/crates/season-harness/examples/continental_season_study.rs` |
| `src-tauri/crates/season-harness/examples/data17_fp.rs` | `src-tauri/crates/season-harness/examples/recorded_history_matched_careers.rs` |
| `src-tauri/crates/season-harness/examples/data17_squads.rs` | `src-tauri/crates/season-harness/examples/opening_squad_strength.rs` |
| `src-tauri/crates/season-harness/examples/europe4_study.rs` | `src-tauri/crates/season-harness/examples/league_phase_draw_study.rs` |
| `src-tauri/crates/season-harness/examples/playtest16.rs` | `src-tauri/crates/season-harness/examples/delegated_club_squad_study.rs` |
| `src-tauri/crates/season-harness/examples/realism18_consistency.rs` | `src-tauri/crates/season-harness/examples/match_report_consistency.rs` |
| `src-tauri/crates/season-harness/examples/realism18_diag.rs` | `src-tauri/crates/season-harness/examples/managed_club_lineup_study.rs` |
| `src-tauri/crates/season-harness/examples/realism18_gap.rs` | `src-tauri/crates/season-harness/examples/quality_gap_results.rs` |
| `src-tauri/crates/season-harness/examples/realism18_league.rs` | `src-tauri/crates/season-harness/examples/domestic_league_tables.rs` |
| `src-tauri/crates/season-harness/examples/realism18_m12events.rs` | `src-tauri/crates/season-harness/examples/m12_event_record_probe.rs` |
| `src-tauri/crates/season-harness/examples/realism18_m12ratings.rs` | `src-tauri/crates/season-harness/examples/m12_rating_distribution_probe.rs` |
| `src-tauri/crates/season-harness/examples/realism18_pair.rs` | `src-tauri/crates/season-harness/examples/scoreline_likelihood.rs` |
| `src-tauri/crates/season-harness/examples/realism18_routes.rs` | `src-tauri/crates/season-harness/examples/recruitment_route_study.rs` |
| `src-tauri/crates/season-harness/examples/realism18_subs.rs` | `src-tauri/crates/season-harness/examples/ai_substitution_study.rs` |
| `src-tauri/crates/season-harness/examples/realism18_tactics.rs` | `src-tauri/crates/season-harness/examples/assistant_tactical_plan_study.rs` |
| `src-tauri/crates/season-harness/examples/realism3_calendar_audit.rs` | `src-tauri/crates/season-harness/examples/domestic_calendar_audit.rs` |
| `src-tauri/crates/season-harness/examples/realism3_market_bench.rs` | `src-tauri/crates/season-harness/examples/transfer_market_bench.rs` |
| `src-tauri/crates/season-harness/examples/realism3_value_drift.rs` | `src-tauri/crates/season-harness/examples/market_value_drift.rs` |
| `src-tauri/crates/season-harness/examples/realism3b_offer_audit.rs` | `src-tauri/crates/season-harness/examples/incoming_offer_audit.rs` |
| `src-tauri/crates/season-harness/examples/realism3b_revalue_cost.rs` | `src-tauri/crates/season-harness/examples/seasonal_revaluation_cost.rs` |
| `src-tauri/crates/season-harness/examples/realism3b_valuation_audit.rs` | `src-tauri/crates/season-harness/examples/active_valuation_audit.rs` |
| `src-tauri/crates/season-harness/tests/data8_opening_registration.rs` | `src-tauri/crates/season-harness/tests/opening_registration.rs` |
| `src-tauri/crates/season-harness/tests/europe4_continental.rs` | `src-tauri/crates/season-harness/tests/continental_competitions.rs` |
| `src-tauri/crates/season-harness/tests/f3_fast_forward.rs` | `src-tauri/crates/season-harness/tests/fast_forward_equivalence.rs` |
| `src-tauri/crates/season-harness/tests/f50_consequences.rs` | `src-tauri/crates/season-harness/tests/match_consequences.rs` |
| `src-tauri/crates/season-harness/tests/f50_storage.rs` | `src-tauri/crates/season-harness/tests/match_storage_cost.rs` |
| `src-tauri/crates/season-harness/tests/f51_finance_flows.rs` | `src-tauri/crates/season-harness/tests/finance_flows.rs` |
| `src-tauri/crates/season-harness/tests/f51_journal_fold.rs` | `src-tauri/crates/season-harness/tests/finance_journal_fold.rs` |
| `src-tauri/crates/season-harness/tests/f51_load_profile.rs` | `src-tauri/crates/season-harness/tests/career_load_profile.rs` |
| `src-tauri/crates/season-harness/tests/f51_world_health.rs` | `src-tauri/crates/season-harness/tests/world_health_study.rs` |
| `src-tauri/crates/season-harness/tests/f53_finance_study.rs` | `src-tauri/crates/season-harness/tests/thirty_season_finance_study.rs` |
| `src-tauri/crates/season-harness/tests/f53_financial_stability.rs` | `src-tauri/crates/season-harness/tests/financial_stability.rs` |
| `src-tauri/crates/season-harness/tests/f54_squad_study.rs` | `src-tauri/crates/season-harness/tests/thirty_season_squad_study.rs` |
| `src-tauri/crates/season-harness/tests/i1_fm24_reload.rs` | `src-tauri/crates/season-harness/tests/fm24_reload.rs` |
| `src-tauri/crates/season-harness/tests/i4_strategic_ai.rs` | `src-tauri/crates/season-harness/tests/strategic_ai_career.rs` |
| `src-tauri/crates/season-harness/tests/i5_career.rs` | `src-tauri/crates/season-harness/tests/tactical_intelligence_career.rs` |
| `src-tauri/crates/season-harness/tests/i5_i9_integration.rs` | `src-tauri/crates/season-harness/tests/tactics_and_staff_integration.rs` |
| `src-tauri/crates/season-harness/tests/i5_typical_readings.rs` | `src-tauri/crates/season-harness/tests/tactical_typical_readings.rs` |
| `src-tauri/crates/season-harness/tests/i7_scouting_youth.rs` | `src-tauri/crates/season-harness/tests/scouting_and_youth.rs` |
| `src-tauri/crates/season-harness/tests/i9_staff_training.rs` | `src-tauri/crates/season-harness/tests/staff_training.rs` |

## Script folders

| Old | New |
|---|---|
| `scripts/apfm/` | `scripts/m12/` |
| `scripts/balance11/` | `scripts/economy-studies/` |
| `scripts/beta13/` | `scripts/ui-audits/` |
| `scripts/final15/` | `scripts/post-match-audits/` |
| `scripts/gameplay9/` | `scripts/long-career-studies/` |
| `scripts/f51-m12-realism-gate.sh` | `scripts/m12/realism-gate-goals-and-shots.sh` |
| `scripts/f52-m12-realism-gate.sh` | `scripts/m12/realism-gate-panel.sh` |

## Left unchanged on purpose

- **Upstream-derived documents** (`docs/ARCHITECTURE.md`, `GAME_SYSTEMS.md`, `MATCH_SIMULATION.md`, `DESIGN_SYSTEM.md`, `MCP_SERVER.md`, `SAVE_SYSTEM_DESIGN.md`, `DEFINITIONS.md`, `GETTING_STARTED.md`, the beta-testing guides, `LINUX_GRAPHICS.md`, `FAST_FORWARD.md`, `docs/modding/`, `docs/roadmap/`): they come from OpenFoot Manager, other files and tests link to them, and renaming them would only add merge friction with the upstream project.
- **Compatibility contracts:** the save directory, `com.apfootballmanager.app`, the world installation paths, the `apfm-import` binary, the `apfm-match-lab` dependency pin and every save field and translation key.
- **Tests whose names are phase codes** (`p4_*`, `p47_*`, `p5_*`, `p6_*`, `p61_*`, `m3_*`, `measure_*`): measurement studies cited by many archived commands. They are listed in `repository-maintenance.md` as candidates for a later rename.
- **Six paths that never existed.** Older reports cite `docs/APFM_ECONOMY_TRANSFER_REPORT.md`, `docs/APFM_FM24_ROSTER_FIXES.md`, `docs/APFM_REMAINING_GAPS.md`, `docs/APFM_RUN_F5_4_SQUAD_INTELLIGENCE_AND_DELEGATION.md`, `docs/FM24_IMPORT_VALIDATION.md` and `docs/FM24_IMPORT_IMPLEMENTATION.md`; they were never committed here (reports written in sibling checkouts). `scripts/check-doc-links.mjs` lists them so they are not mistaken for broken links.
