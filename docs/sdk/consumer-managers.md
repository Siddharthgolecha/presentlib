# Offline native consumers

The full wrapper pins five optional dependencies. Yarn Classic resolves all five before applying the operating system filter. A complete archive directory lets the fixture generate a frozen Yarn lock with local paths and SHA-1 checksums. pnpm receives local archive overrides in its consumer workspace. Neither route rewrites the production wrapper. Both use fresh stores, disabled lifecycle scripts and offline mode.

Supply a flat directory with a single full wrapper and the five matching platform archives. Obtain each archive from its native builder. Verify release manifest hashes before collecting them. Run on a supported host with Node 24 and tar. Provision the managers separately, then run the offline fixture:

```sh
npm install --prefix "$RUNNER_TEMP/sdk-managers" --ignore-scripts --no-audit --no-fund yarn@1.22.22 pnpm@11.25.0
YARN_CLI="$RUNNER_TEMP/sdk-managers/node_modules/yarn/bin/yarn.js" \
PNPM_CLI="$RUNNER_TEMP/sdk-managers/node_modules/pnpm/bin/pnpm.cjs" \
node scripts/qualify-managers.cjs target/merged-native
```

The nested consumer imports the wrapper and compiles a slide to PPTX. A fresh process then checks that an incompatible installed addon version produces the expected cause. This negative case replaces only the consumer's detached package metadata after a successful run.

## Windows x64 partial archive run

With the two real Windows archives, set YARN_CLI to Yarn Classic's bin/yarn.js and put pnpm on PATH. Run `node scripts/qualify-managers.cjs target/q23stage --host-only`. pnpm 11.25.0 passed nested compilation and mismatch handling. Yarn 1.22.22 required the absent Linux archive during offline fetch. The host-only switch accepts that precise missing foreign package failure for reproduction. A green host-only stress result does not qualify Yarn. Full qualification requires the six archives without this switch.
