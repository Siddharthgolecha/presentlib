# Staging npm packages

From the workspace root run the following on each matching build host, using a fresh output directory. Replace the DLL with libpresentlib_node.so on Linux or libpresentlib_node.dylib on macOS.

```sh
cargo build --locked --release -p presentlib-node
node scripts/stage-native.cjs target/sdk23 target/release/presentlib_node.dll
```

The script packs the platform addon with its OS and CPU constraints and the wrapper with exact-version optional dependencies. Inspect sha256.json and npm pack output. In a new directory install both matching tarballs together with npm install --offline --omit=dev --ignore-scripts --no-audit --no-fund followed by their absolute paths. The source checkout also accepts an explicit local presentlib_node.node beside index.cjs. Only use an addon from the same build. Browser staging is covered in [browser.md](browser.md).

| Target | Qualification |
| --- | --- |
| Windows x64 | Node 18.20.8 and 26.15.1, see evidence for archive hashes |
| Linux glibc x64 | SDK workflow candidate, minimum glibc pending runner inspection |
| Linux glibc arm64, macOS arm64 and x64 | Optional package names reserved in the manifest, execution pending |
| musl, Windows arm64 | Outside staging matrix |

Node 18 remains the declared minimum. Confirm each supported Node version against the same matching native binary before release. Verify architecture, engine version, npm integrity, font licenses and the wrapper version in every manifest. Check that the wrapper contains declarations and excludes the local binary and tests. Keep the native package private during staging.

For an authorized future release, verify scope ownership, align optional versions with the workspace, stage each platform package first, verify installs from the intended registry, then release the wrapper and standalone browser package. If an install fails, restore the previous distribution tag and deprecate the affected version. Issue corrected archives with a new version. Keep checksums and the prior binaries for rollback.
