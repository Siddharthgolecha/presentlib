# TypeScript and staged native Node package

Use the [clean-install steps](../../examples/sdk/README.md) on a supported host. The platform tarball includes index.cjs, package.json, index.d.ts, a generated spec.d.ts and the target-specific addon. The package is private. Use the tarball in a local application with no imports from the source checkout.

```ts
import { Presentation, capabilities } from "@presentlib/native";

export async function report() {
  const deck = new Presentation("Quarterly results");
  const overview = deck.addSlide("overview");
  overview.addTitle("headline","Quarterly results");
  const group = overview.row("results",{gap:"16pt"});
  group.addText("sales","Revenue grew by 12%",{flex:"1"});
  group.addText("costs","Operating margin increased",{flex:"1"});
  if (capabilities().schemaVersion !== 1) throw Error("Incompatible authoring module");
  const result = await deck.compile({strict:false,outputs:["pptx","layout"]});
  if (!result.ok) throw Error(JSON.stringify(result.diagnostics));
  if (!result.pptxBase64) throw Error("Missing slide output");
  return Uint8Array.from(atob(result.pptxBase64), c => c.charCodeAt(0));
}
```

Both native source and direct operations have a shared typed request. The result can be consumed without the convenience builder. Use [the async executable](../../examples/sdk/author.cjs) from a clean folder, [author.ts](../../examples/sdk/author.ts) to see argument types and [native.ts](../../examples/sdk/native.ts) for the negative type checks. For a deck data structure use the explicit version-one object. addSlide accepts a specification or creates a slide from a string ID. addText and the container methods construct authored intent. A complete element can also be attached through add.

Use await compile(request) for off-thread work. Strict validation, virtual paths, asset key conflicts, capability requests, overflow and incomplete input are in the Rust compiler. The synchronous pptxBytes convenience returns native bytes. A failed compile reports structured errors. Check ok before using the optional data fields. For trusted large workloads bound the number of concurrent jobs at the service, because the native task pool is also used by other Node internals. There are no cross-platform file claims beyond the checks recorded in the [evidence](phase-2-1-evidence.md).

Regenerate declarations with node examples/sdk/generate-types.cjs from the repository root and run the command again with --check. The browser consumes only TypeScript types. Run node playground/node_modules/typescript/bin/tsc --noEmit --strict --module node16 --target es2022 author.ts native.ts against those two example files in the staging directory with the installed package. Copy the compiler's absolute path before changing directories.

### Platform policy

Use [Node-API](https://nodejs.org/api/n-api.html) 6 or newer and an installed binary for the same target triple. The staging matrix uses Node 22 and 24 on Windows and Linux x64. The recorded local host ran Node 26.15.1. See [the official release schedule](https://nodejs.org/en/about/previous-releases). Linux and hosted multi-version results are pending on a maintainer CI run. External registry ownership, publishing, automatic downloads, signing and ARM64 distribution remain outside this branch.
