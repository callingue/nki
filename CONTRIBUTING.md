# Contributing to NKI

NKI uses [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/#specification). This guide explains how to split changes, write commit messages, and verify what goes into each commit.

## When to commit

Commit frequently. **Make a separate commit for each completed, verified substep.** Keep each commit focused on a single change that can be described and reviewed on its own. Adding the YAML parser, wiring up the CLI command, and validating dependencies are three examples.

When planning work, include a proposed commit message for every stage and every substep. The stage message can serve as the squash-merge title if the project uses squash merges. Once the substeps are committed, their history records the completed stage.

Before committing, review your changes. Use `git add -p` to stage part of a tracked file when it contains changes for more than one commit. Run the relevant checks for Rust changes. [Pro Git — Commit Guidelines](https://git-scm.com/book/en/v2/Distributed-Git-Contributing-to-a-Project)

```sh
git status --short
git diff
cargo fmt --check
cargo test --locked
git add -p
git diff --cached
git commit -m "fix(plan): reject unknown job dependencies"
```

For a new file, stage it explicitly with a command such as `git add src/plan.rs`. Review the staged patch with `git diff --cached` before committing. [Git add](https://git-scm.com/docs/git-add) · [Git commit](https://git-scm.com/docs/git-commit)

## Install the local commit message hook

Install Cocogitto on macOS, then run the hook installer from the repository root:

```sh
brew install cocogitto
cog install-hook commit-msg
```

The installer reads `cog.toml` and registers a local Git hook. Run it once per clone and again after changing the hook configuration. Keep `cog` on your `PATH` when committing, including when you use a Git GUI.

Git runs `commit-msg` before recording a commit. If the hook rejects your message, correct it and run `git commit` again. To try the same validation without creating a commit, run these commands individually:

```sh
cog verify 'docs: explain the commit message hook'
cog verify 'update docs'
```

The first message passes. The second fails because it lacks a Conventional Commit type and separator. [Cocogitto installation](https://formulae.brew.sh/formula/cocogitto) · [Managing Git hooks](https://docs.cocogitto.io/guide/git_hooks.html) · [Verifying commit messages](https://docs.cocogitto.io/guide/verify.html)

## Commit message format

Start with the type, an optional scope in parentheses, and an optional `!` for a breaking change. Follow that with a colon, a space, and the description.

```text
feat(cli): add the plan command
```

Write the subject in English. Start the description with an imperative verb and omit the final period. Use a lowercase scope that identifies the part of NKI you changed, such as `cli`, `config`, `plan`, `runner`, or `release`. You can omit the scope for a project-wide change.

| Type | Use it for | Example |
| --- | --- | --- |
| `feat` | A new capability | `feat(cli): add the plan command` |
| `fix` | A correction to existing behavior | `fix(config): reject duplicate job names` |
| `docs` | Documentation changes | `docs: document the commit workflow` |
| `test` | Changes limited to tests or fixtures | `test(plan): cover self-dependency cycles` |
| `refactor` | Code restructuring that preserves behavior | `refactor(plan): separate graph validation from sorting` |
| `perf` | A performance improvement | `perf(plan): reuse dependency counts` |
| `style` | Code formatting | `style(config): format parser declarations` |
| `build` | Build configuration, dependencies, or tooling | `build: initialize the Rust package` |
| `ci` | CI configuration | `ci: run Rust checks on pull requests` |
| `chore` | Routine project maintenance | `chore: ignore Cargo build output` |
| `revert` | Reversal of an earlier change | `revert(cli): remove the experimental plan flag` |

Conventional Commits defines `feat` and `fix` and allows additional types. The table lists the types used in NKI. Include tests that verify a feature or fix in the same commit when they are part of that change. [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/#specification)

## Message bodies and trailers

Add a body when the reason for the change, its consequences, or the migration steps need explanation. Separate the subject, body, and trailer block with blank lines. Trailers generally use the `Token: value` form. Conventional Commits also allows forms such as `Refs #42`. Use hyphens between words in a trailer token, with `BREAKING CHANGE` as the exception. A trailer value can span multiple lines. When reverting a change, reference the original commit hash in a `Refs:` trailer. [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/#specification) · [Git trailers](https://git-scm.com/docs/git-interpret-trailers)

```text
fix(plan): report the actual dependency cycle

Show the jobs on the closed path so downstream jobs do not
obscure the source of the failure.

Refs: #42
```

## Breaking changes

In NKI, use both a `!` in the subject and a `BREAKING CHANGE:` trailer with migration instructions. Conventional Commits accepts either marker on its own and allows the marker with any type. Write the trailer token in uppercase. The specification treats `BREAKING-CHANGE` as equivalent to `BREAKING CHANGE`.

For a stable public API under SemVer, a breaking change corresponds to a major release, a backward-compatible feature to a minor release, and a backward-compatible fix to a patch release. SemVer treats `0.y.z` as initial development. [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/#specification) · [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html)

```text
feat(config)!: rename jobs to tasks in pipeline YAML

BREAKING CHANGE: Rename the top-level jobs key to tasks.
```

## Example stages and substeps

| Work | Commit message |
| --- | --- |
| Stage 1. Read the configuration and list dependencies | `feat(cli): read pipeline YAML and list job dependencies` |
| 1.1. Create the Cargo package | `build: initialize the Rust package` |
| 1.2. Add the YAML parser and an example | `feat(config): parse pipeline jobs and dependencies` |
| 1.3. Add the CLI command and output | `feat(cli): list job dependencies with nki plan` |
| 1.4. Test invalid configuration | `test(config): cover invalid dependency fields` |
| Stage 2. Validate and order jobs | `feat(plan): validate and order pipeline jobs` |
| 2.1. Validate job references | `feat(plan): report unknown job dependencies` |
| 2.2. Order jobs by dependency | `feat(plan): order jobs by dependency` |
| 2.3. Report cycles | `feat(plan): report dependency cycle paths` |

## Container engine smoke tests

The engine smoke tests run NKI against a real Docker or Podman instance. They verify that tasks run in dependency order and that NKI skips a dependent task after its prerequisite fails. A regular `cargo test --locked` skips these tests so it can run on a machine without a container engine.

From the repository root, set `NKI_CONTAINER_SOCKET` for the engine you want to test:

- **Docker on macOS or Linux.** If the active Docker context uses a Unix socket, run `export NKI_CONTAINER_SOCKET="$(docker context inspect --format '{{.Endpoints.docker.Host}}')"`. For a standard Linux installation, the socket is typically `/var/run/docker.sock`. Rootless Docker typically uses `$XDG_RUNTIME_DIR/docker.sock`. [Docker contexts](https://docs.docker.com/engine/manage-resources/contexts/) · [Rootless Docker](https://docs.docker.com/engine/security/rootless/tips/)
- **Podman on macOS.** With Podman Machine running, run `export NKI_CONTAINER_SOCKET="$(podman machine inspect --format '{{.ConnectionInfo.PodmanSocket.Path}}')"`. Pass the machine name to `inspect` if you use a machine other than the default. [Podman Machine inspect](https://docs.podman.io/en/latest/markdown/podman-machine-inspect.1.html)
- **Podman on Linux.** For rootless Podman, run `export NKI_CONTAINER_SOCKET="$XDG_RUNTIME_DIR/podman/podman.sock"`. The Podman API socket must be active. On a systemd user session, you can start it with `systemctl --user start podman.socket`. A rootful Podman service typically uses `/run/podman/podman.sock`. [Podman system service](https://docs.podman.io/en/stable/markdown/podman-system-service.1.html)

```sh
cargo run --locked -- engine-ping
cargo test --locked --test engine_smoke -- --ignored
```

The expected result is `2 passed`. If `engine-ping` fails, check the socket and whether the engine is running. If the ping succeeds but a test fails, read the test's error output. The tests use Alpine, so the first run may need to pull the image.

### Compatibility results

Record the **server** version from `docker version` or `podman version`. The OS column refers to the host running NKI. Mark a row as `Passed` only after both tests pass.

| OS | Engine | Engine version | Result | Notes |
| --- | --- | --- | --- | --- |
| macOS | Docker | — | Not tested | Smoke test results pending |
| macOS | Podman | — | Not tested | Smoke test results pending |
| Linux | Docker | — | Not tested | Smoke test results pending |
| Linux | Podman | — | Not tested | Smoke test results pending |
