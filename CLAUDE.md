# AGENTS.md

This file contains instructions for AI coding agents working on this project.

## Project Overview

J-PlatPat CLI — A Rust-based command-line tool for fetching patents from J-PlatPat (Japan Patent Office).

## Rules

### Git

- Use **conventional commits** (e.g., `feat:`, `fix:`, `refactor:`, `chore:`). Commit messages are in **English**.
- **NEVER** use `git commit --no-verify`. The pre-commit hook exists to enforce quality. If it fails, fix the issue.
- Do not force-push to `main`.

### Code Quality

- Run `mise run pre-commit` before committing. This runs `cargo fmt --check`, `cargo clippy -D warnings`, and `cargo test`.
- Follow existing patterns in the codebase.
- Make small, focused changes.

### Language

- Code comments, commit messages, **Pull Requests**, and **Artifacts** (Implementation Plans, Walkthroughs, Tasks): **English**
- Responses to the user: **日本語**

## Project Structure

```
src/                    # Rust source code
e2e/                    # E2E tests (CLI-level, using assert_cmd)
scripts/                # Build and setup scripts (build.sh, up.sh, setup.sh)
flake.nix               # Nix flake for reproducible Docker image
mise.toml               # Task definitions (fmt, clippy, test, pre-commit)
```

## Tools

| Command | Description |
|---|---|
| `mise run fmt` | Check formatting with `cargo fmt` |
| `mise run clippy` | Lint with `cargo clippy` |
| `mise run test` | Run tests with `cargo test` |
| `mise run coverage` | Generate test coverage report |
| `mise run pre-commit` | Run all of the above |

## Development Container

The dev environment uses a Nix flake-based Docker image managed via mise tasks.

- **Build**: `mise run build` — Build the Docker image with Nix
- **Start**: `mise run up` — Start the dev container
- **Setup**: `mise run setup` — Configure git, Rust, Claude CLI, MCP tools, and skills inside the container
- **Attach**: `mise run attach` — Open a shell inside the running container
- **Stop**: `mise run down` — Stop and remove the container
