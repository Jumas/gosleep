# Build and Release

## Prerequisites

- Rust stable, MSRV 1.85, edition 2024.
- Windows: MSVC target `x86_64-pc-windows-msvc`.
- Linux cross build: target `x86_64-pc-windows-gnu` and the `mingw-w64-gcc` package.

## Build

Windows:

```powershell
cargo build --release
```

Linux:

```bash
cargo build --release --target x86_64-pc-windows-gnu
```

Release builds use the `windows` subsystem and have no console. Debug builds keep the console for logs.

## Resources (build.rs)

- `winres` embeds the icon `gosleep.ico` as resource 101.
- The manifest enables Common Controls v6 (for TaskDialog) and PerMonitorV2 DPI awareness.
- Version fields: CompanyName "Jumas Labs", ProductName "gosleep", version from `Cargo.toml`.
- On a Linux host, `build.rs` uses `x86_64-w64-mingw32-windres` and `-ar`.
- For GNU targets, `build.rs` passes `resource.o` to the linker. Without it, GNU ld drops the resources.

## Checks

| Check | Command |
|-------|---------|
| Format | `cargo fmt --all -- --check` |
| Lint | `cargo clippy --all-targets -- -D warnings` |

On Linux, add `--target x86_64-pc-windows-gnu` to clippy.

`.pre-commit-config.yaml` runs both checks and validates Conventional Commits:

```bash
pre-commit install -t pre-commit -t commit-msg
```

## CI

`.github/workflows/ci.yml` runs on pushes and pull requests to `main`, and every Monday at 06:00 UTC.

| Job | Runner | Steps | Runs on schedule |
|-----|--------|-------|------------------|
| Format & Lint | `windows-latest` | fmt, clippy, release build | No |
| Dependency audit | `ubuntu-latest` | `cargo deny check` | Yes |

`deny.toml` configures `cargo deny`:

- Graph: only Windows targets (`x86_64-pc-windows-msvc`, `x86_64-pc-windows-gnu`).
- Advisories: RustSec vulnerabilities, unmaintained and yanked crates fail the job.
- Licenses: MIT, Apache-2.0, Unicode-3.0, Unlicense.
- Sources: crates.io only. Wildcard versions are not allowed.

## Code Scanning

`.github/workflows/codeql.yml` runs CodeQL with `build-mode: none`. It uses the same triggers as CI.

| Language | Runner | Reason |
|----------|--------|--------|
| `rust` | `windows-latest` | `windows-sys` resolves only on Windows. |
| `actions` | `ubuntu-latest` | Checks the workflow files. |

Results go to the Security tab. Secret scanning and push protection are enabled in the repository settings.

## SonarQube Cloud

`.github/workflows/sonar.yml` runs on pushes and pull requests to `main`, on `windows-latest`.

1. It writes a Clippy JSON report to `clippy-report.json`.
2. `SonarSource/sonarqube-scan-action` uploads the analysis with the report.

- `sonar-project.properties` sets the organization `jumas` and the project `Jumas_gosleep`.
- Sources: `src`, `build.rs`, and `.github`. Sonar also checks the workflow files.
- The token is the repository secret `SONAR_TOKEN`. Without it, the scan step is skipped.
- Automatic Analysis must stay off in the Sonar project. Otherwise the CI scan fails.

## Action Pinning

Third-party actions are pinned to a full commit SHA. A comment holds the version, for example `# v2.9.3`.
Actions from `actions/*` and `github/*` use version tags. Dependabot updates both forms.

## Dependency Updates

`.github/dependabot.yml` opens monthly update pull requests:

- `cargo`: minor and patch updates in one group. Releases younger than 7 days are skipped.
- `github-actions`: action versions in the workflows.

Enable Dependabot alerts and security updates in the repository settings.

## Release

1. Push a tag `vX.Y.Z`.
2. `.github/workflows/release.yml` generates the release notes with git-cliff and `cliff.toml`.
3. It creates a GitHub release with these notes.
4. It sets the `Cargo.toml` version from the tag.
5. It builds `x86_64-pc-windows-msvc` and uploads `gosleep-x86_64-pc-windows-msvc.zip`.

Release notes:

- They list the Conventional Commits since the previous tag, grouped by type (Features, Bug Fixes, ...).
- Commits without a Conventional Commits prefix are left out.
- A "Full Changelog" link compares the tag with the previous one.
