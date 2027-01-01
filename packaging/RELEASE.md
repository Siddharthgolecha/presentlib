# Releasing presentlib

## Before tagging

Use GitHub Actions → **Release candidate** → **Run workflow** and choose
`release/v0.12.0`. The workflow must exist on the default branch. From a checkout
of the candidate, the equivalent commands are:

```sh
gh workflow run release-candidate.yml --ref release/v0.12.0
gh run list --workflow release-candidate.yml --limit 3
```

Use the run ID for the exact candidate SHA. Wait for a green run. Each job builds
with the locked dependencies on its own hosted machine (Apple Silicon, Intel Mac,
Windows x64 GNU, or Linux x64 and ARM64). It checks the CLI version, builds the
hello deck in strict mode, decompiles it and rebuilds it. Both PowerPoint packages
must contain readable presentation and slide XML. The Windows test strips developer
tools from PATH. The Mac test checks the architecture and linked libraries.

Download the combined artifact within 14 days into a new directory. Run from
the repository root on Linux or macOS with GitHub CLI and Python 3.11+:

```sh
set -eu
sha=$(git rev-parse HEAD)
gh run download "$run_id" -n "release-candidate-$sha" -D "target/candidate-$run_id"
cd "target/candidate-$run_id"
test "$(cat COMMIT)" = "$sha"
shasum -a 256 -c SHA256SUMS
```

Set `run_id` to the numeric ID before running the commands. Check that main and
the release branch still point at this SHA, normal CI and Docs passed, and
the date in CHANGELOG.md matches the planned tag date. If the commit changes,
run the candidate workflow again. The workflow has read-only repository access
and creates no tag or public release.

## After approval

1. Tag the verified SHA with an annotated tag (`v0.12.0`) and push
   that tag. The Docs workflow builds the tagged site.
2. From the downloaded directory, run
   `gh release create v0.12.0 --repo Siddharthgolecha/presentlib --verify-tag --draft --title "Presentlib v0.12.0" --notes-file notes.md presentlib-*.tar.gz presentlib-*.zip presentlib-*.pkg presentlib-*.exe presentlib-*.deb presentlib-*.rpm SHA256SUMS`.
   Inspect the draft, check the downloads against SHA256SUMS and publish it.
   Use the tested archives unchanged. Publishing triggers release-note sync.
3. Once both Mac URLs work, update the version and both SHA-256 values in
   `packaging/homebrew/presentlib.rb` and the tap together. Run
   `brew test presentlib` on both architectures. Windows users can verify
   the ZIP with `Get-FileHash -Algorithm SHA256 .\presentlib-x86_64-pc-windows-gnu.zip`
   before extracting it and running `.\presentlib.exe --version`.

These CLI checks do not launch Microsoft PowerPoint. For a visual check, open a
generated deck on a device with PowerPoint before publishing.

The macOS packages and Windows installer produced by this workflow are unsigned;
the operating systems may warn or block them. Set up signing and macOS
notarization and verify the signed artifacts before presenting them as trusted
installers. Linux binaries target glibc 2.39 or newer; test both package formats
on the intended distributions before release. Publish only the exact verified
artifacts and update the checksums after any signing step.

## Native editability checks

From v0.11 on, keep PowerPoint-authored references separate from Presentlib-generated
round-trip tests. Save references containing a filled and stroked freeform with
straight and Bézier segments, a rotated group with an attached connector, a
video with selectable WebVTT tracks, and two embedded 3D models with default
and edited initial views. Record the PowerPoint version and platform.

Use `presentlib decompile` and `presentlib verify --native --fail-on-loss` to
check package recovery. Open both the Presentlib export and the rebuilt deck
in desktop PowerPoint. Check that you can edit freeform points, rotate the group
without losing the connector, toggle captions, and rotate each model from its
initial view. Save copies and reopen them. Package tests alone do not qualify
these controls.

## Signing on trusted build hosts

Run these steps on the corresponding native build host after compilation and
before verification and artifact upload. The default candidate jobs build unsigned
artifacts. Keep signing keys in the host certificate store or keychain.

- On each Mac set MAC_APP_IDENTITY and MAC_INSTALLER_IDENTITY to the Developer ID
  Application and Installer identities and NOTARY_PROFILE to the saved notarytool
  profile. Run bash scripts/sign-macos.sh before creating the tarball so both
  formats contain the same signed binary. Recreate the tarball from the signed
  executable if it already exists.
- On Windows set PRESENTLIB_VERSION as in the candidate workflow, point
  WINDOWS_CERT_THUMBPRINT at the current user's signing certificate, and set
  WINDOWS_TIMESTAMP_URL to the issuer's timestamp server. With the SDK signtool
  on PATH run packaging/windows/sign.ps1 before creating the ZIP.

Run the native verification steps against these outputs and collect them with
scripts/check-binaries.py collect to generate the final checksums.
