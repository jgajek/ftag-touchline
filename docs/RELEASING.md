# Versioned releases

Touchline uses `MAJOR.MINOR.PATCH` versions and matching Git tags (`v0.23.27`).
Tagged versions are published as regular GitHub releases and marked latest.

1. Run `./scripts/set-version.ps1 -Version 0.23.28` for the next release.
2. Write `releases/0.23.28.md`, describing changes, validation and known issues.
3. Run `./scripts/check-version.ps1`, Rust tests and relevant UI tests.
4. Commit the changes and push `main`.
5. Create an annotated tag at the reviewed commit and push that tag:

   ```powershell
   git tag -a v0.23.28 -m 'Touchline 0.23.28'
   git push origin v0.23.28
   ```

The tag workflow checks version consistency, runs library and advisor tests,
builds the Windows x64 app with NSIS, verifies installation and uninstallation,
and publishes the installer, portable ZIP, release notes and `SHA256SUMS.txt`.
The workflow does not publish if a preceding step fails. Existing releases are
not overwritten: corrections receive a new patch version and tag.

For local packaging, install NSIS and run:

```powershell
./scripts/package-release.ps1 -NsisPath 'C:/Program Files (x86)/NSIS/makensis.exe'
./tests/installer-roundtrip.ps1
```

The version check covers Cargo.toml, Cargo.lock, Tauri configuration, NSIS and
release notes. `dist/` is excluded from Git; downloadable builds belong to
GitHub Releases. A source push alone does not create a release.

Local research databases, extracted scripts, saves, raw captures, runtime data,
and generated build output are excluded. `tests/fixtures/` contains the curated
regression inputs needed by the automated tests. Additional browser and live
game suites may require local captures, Playwright or an installed game; they
are run separately from the portable CI checks.

Advisor suites report elapsed times without failing correctness checks on
variable-speed hosted runners. CI bounds the advisor step to five minutes to
catch hangs. To enforce the original two-second performance budgets on a
controlled machine, run:

```powershell
$env:FTAG_PERF_MAX_MS = '2000'
try {
    node tests/club-advisor-engine.cjs
    if ($LASTEXITCODE -ne 0) { throw 'Club advisor checks failed' }
    node tests/facility-advisor.cjs
    if ($LASTEXITCODE -ne 0) { throw 'Facility advisor checks failed' }
} finally { Remove-Item Env:FTAG_PERF_MAX_MS }
```
