# Staging npm packages

From the workspace root run the following on each matching build host, using a fresh output directory. Replace the DLL with libpresentlib_node.so on Linux or libpresentlib_node.dylib on macOS.

```sh
cargo build --locked --release -p presentlib-node
node scripts/stage-native.cjs target/sdk23 target/release/presentlib_node.dll
```

The script packs the platform addon with its OS and CPU constraints and the wrapper with exact-version optional dependencies. Inspect sha256.json and npm pack output. In a new directory install both matching tarballs together with npm install --offline --omit=dev --ignore-scripts --no-audit --no-fund followed by their absolute paths. The source checkout also accepts an explicit local presentlib_node.node beside index.cjs. Only use an addon from the same build. Browser staging is covered in [browser.md](browser.md).

| Target | Qualification |
| --- | --- |
| Windows x64 | Node 18.20.8, 22.24.0, 24.24.0 and 26.15.1 all passed the installed release smoke and native transport tests |
| Linux glibc x64 | [Ubuntu 26.04 release](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400417) on Node 24.24.0, plus installed conformance on 22 and 24. Minimum glibc remains unqualified. |
| Linux glibc arm64 | [Ubuntu 24.04 ARM release](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400365) on Node 24.24.0 |
| macOS arm64 | [macOS 15 Apple Silicon release](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400592) on Node 24.24.0 |
| macOS x64 | [macOS 15 Intel release](https://github.com/Siddharthgolecha/presentlib/actions/runs/53198006406/job/164738400490) on Node 24.24.0 |
| musl, Windows arm64 | Outside staging matrix |

Node 18 remains the declared minimum. Confirm each supported Node version against the same matching native binary before release. Verify architecture, engine version, npm integrity, font licenses and the wrapper version in every manifest. Check that the wrapper contains declarations and excludes the local binary and tests. Keep the native package private during staging.

For an authorized future release, verify scope ownership, align optional versions with the workspace, stage each platform package first, verify installs from the intended registry, then release the wrapper and standalone browser package. If an install fails, restore the previous distribution tag and deprecate the affected version. Issue corrected archives with a new version. Keep checksums and the prior binaries for rollback.

### Offline package managers

The wrapper and the host-specific archive must be in the same install transaction. Windows x64 ran the release smoke on npm and pnpm 11 with lifecycle scripts disabled. Verify with node installed.mjs and PRESENTLIB_PACKAGE=@presentlib/native node --test native.test.cjs in the consumer. Copy resolution.mjs beside those scripts to exercise missing, corrupt and version-skewed binaries. Run this last test only against an installed wrapper.

Yarn Classic 1.22.22 resolves foreign optional package names even when the application only needs one binary. For an offline smoke test use an empty staging directory and append --local-only to the staging command. That creates a private wrapper for one platform. Keep it separate from the release wrapper. Copy both archives into an empty project, reference the two relative file: tarballs in dependencies and set resolutions for the platform package to the same relative tarball. Run yarn install --offline --production --ignore-scripts --non-interactive --cache-folder ./cache with a fresh cache. The Windows test passed all three transport tests. The full multi-platform wrapper failed offline Yarn resolution because the other CPU packages were absent. Recheck it with every staged platform present before publishing.

The release job in .github/workflows/sdk.yml packs on matching Windows, Linux and macOS runners. It runs the wrapper in a clean production directory with lifecycle scripts disabled. Collect prebuild hashes and the npm file list before evaluating any hosted archive. See [hosted qualification](phase-2-3-evidence.md#hosted-sdk-conformance) for the tested revision and job links.

### Inspect a release candidate

Compare every wrapper, licence and addon path with the staging log. The staging script verifies the file list before recording SHA-256. Wrappers must match across jobs before promotion. Platform and worker packages include the font notices from crates/presentlib-fonts/fonts. The browser package additionally contains both WASI shim notices. On Linux record the maximum GLIBC and GLIBCXX versioned symbols from readelf --version-info and the oldest host that actually passes the smoke. The workflow retains private artifacts for seven days.

Run the following in the clean consumer after copying the installed smoke, resolution and stress scripts. Run the production test with the current working directory completely outside the repository. Import the installed package from that directory so a checkout-local addon cannot satisfy the test.

```sh
node installed.mjs
node resolution.mjs
PRESENTLIB_PACKAGE=@presentlib/native node --test native.test.cjs
PRESENTLIB_PACKAGE=@presentlib/native node node-stress.cjs
```
