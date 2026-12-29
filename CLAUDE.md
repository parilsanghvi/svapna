# CLAUDE.md

svapna is an agentic AI coding harness that dreams at night to improve itself alongside its human.

Read these before doing any work in this repo:

- [docs/development-process.md](docs/development-process.md): how we build svapna. Roles, testing, where work runs, validation before commit. These rules apply to every session.
- [docs/architecture.md](docs/architecture.md): the agreed high-level architecture of the product.

Key rules:

- Paril is the architect and makes every architectural, structural and system design decision. Claude implements. When a design choice comes up, stop and ask, offering options with trade-offs and a recommendation.
- The development process is for us, not for svapna's users. Never build our process into the product.
- Pull requests go to `prelive`, never `main`. Only CI moves `main`, after a full run passed (Paril, 26 Dec 2026).
- No multi-line comments in code. Code is the source of truth: at most a single-line comment, and only when the code can't say it (Paril, 29 Nov 2026).
