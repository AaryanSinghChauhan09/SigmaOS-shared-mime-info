# AGENTS.md — SigmaOS-shared-mime-info

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only.
- Single `main` branch; tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- update-mime-database(1)-compatible freedesktop MIME compiler: reads
  `*.xml` mime packages from `<dir>/packages`, compiles them into
  `<dir>/mime/freedesktop.org.xml` plus the flat index files
  (`globs`, `globs2`, `magic`, `magic2`, `subclasses`, `aliases`,
  `icons`, `generic-icons`, `media`, `fonts`, `treemagic`, `cdata`,
  `root.xml`) matching the shared-mime-info on-disk format.

## Repository Skill

- Read `.agents/skills/sigmaos-shared-mime-info-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
