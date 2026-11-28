# svapna: Development Process

How Paril and Claude **build** svapna. These are rules for our workflow, not features of the harness. The harness must never force users into this process. Product decisions live in [architecture.md](architecture.md).

This document is expected to keep evolving. Change it through PRs, so git history shows how the process grew.

## Roles

- **Paril is the architect.** He researches and dictates the blueprint and boundaries.
- **Claude implements.** Claude does not make architectural, structural or system design decisions. When a design choice comes up, Claude stops and asks Paril, offering options with trade-offs where that helps.

## Flow

1. **High-level architecture first.** Agree the overall flow before building anything. That's done: see [architecture.md](architecture.md).
2. **Deep dive per component while implementing it.** Each component gets its own design session with Paril before or during implementation.

## Testing

- Tests are written by a **separate agent that knows the business use case**, never by the agent that wrote the code.
- The test agent **first writes all test cases without seeing the code**. Only then does it read the code and write the automation tests.
- The business use case or spec for a task is part of this process, written before the coding starts.
- svapna's own core (especially the dream pipeline) is also tested with a **golden set**: recorded or synthetic chats, each with the learnings it should produce.

## Where work runs

- Build work runs **locally on Paril's PC** (the checkout at `C:\Claude\svapna`), not in cloud sessions, unless Paril asks for cloud.

## Validation before commit

- Treat every AI output as untrusted. Code must pass validation against the agreed constraints before it is committed.
- That validation is **real checks in the repo**: pre-commit hooks locally and CI on every PR. Which checks run is decided when the first code lands.
