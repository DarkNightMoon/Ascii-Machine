# Decisions

## Documentation (Milestone 2, commit 2654fea)
- Status files live at the repository root (`README.md`, `FEATURE_MATRIX.md`, `PROJECT_STATE.md`, `IMPLEMENTATION_LOG.md`, `BLOCKERS.md`, `CHANGELOG.md`); reference and guide pages live in `docs/`, one topic per page, linked from `README.md`. No static-site generator: plain Markdown with relative links.
- Voice: plain declarative sentences, code identifiers in backticks, no marketing words; every documented command was run and real output is quoted.
- Hand-written reference (this codebase has no doc generator configured); counts in docs must be re-checked against source when code changes.
- `docs/EFFECT_CATALOG.md` and `FEATURE_MATRIX.md` are the two pages most likely to drift; update them whenever a mode, effect, preset or script is added.
