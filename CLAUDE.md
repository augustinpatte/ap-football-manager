# CLAUDE.md

The project's rules, commands and conventions are in [`AGENTS.md`](AGENTS.md), which is canonical and
shared by every coding tool. Claude Code loads it through the import below; this file adds only what
is specific to Claude Code.

@AGENTS.md

Scoped guidance loads automatically in these trees:

- [`src/CLAUDE.md`](src/CLAUDE.md): frontend (i18n, design tokens, accessibility, stores, invariants)
- [`src-tauri/CLAUDE.md`](src-tauri/CLAUDE.md): backend (crate boundaries, persistence, locking, tests)

---

## Skills

Repeatable procedures. Invoke with the slash command, or let Claude pick one up automatically.

| Skill | Use it when |
|-------|-------------|
| `/add-ui-string` | Adding or changing **any** text a player can see, frontend or backend |
| `/new-ui-surface` | Building a new component, panel, tab, or screen |
| `/add-domain-field` | Adding a field to a `domain` type that must survive save/load |
| `/add-tauri-command` | Exposing new backend behaviour to the frontend over IPC |
| `/add-mcp-tool` | Adding a tool to the MCP server used by AI agents playing the game |
| `/write-tests` | Writing scenario tests for a feature or bug fix, or characterizing behaviour before a refactor |
| `/refactor-to-rules` | Extracting responsibilities to meet quality rules while preserving behaviour |
| `/preflight` | Before opening a PR — the full local verification gauntlet |

## Agents

Read-only reviewers. Point them at your diff before you open a PR.

| Agent | What it looks for |
|-------|-------------------|
| `ofm-architecture-reviewer` | Crate-boundary violations, layering inversions, SOLID and encapsulation smells, files that should be decomposed |
| `i18n-auditor` | Untranslated user-facing strings, missing locale keys, `INTENTIONAL_SAME.json` misuse |
| `ui-accessibility-reviewer` | Hardcoded colours, missing `dark:` pairs, missing focus rings, unlabelled controls, keyboard traps |
| `ofm-dedup-reviewer` | A helper reimplemented under a new name, a second copy of an ordering or mapping, a modal shell rebuilt from scratch |
| `ofm-test-reviewer` | Regression effectiveness, discriminating fixtures, mock fidelity, test layers and scenario coverage |

---
