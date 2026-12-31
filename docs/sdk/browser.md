# Browser and WebAssembly

Use [worker.ts](../../examples/sdk/worker.ts) in an application with the existing Playground compiler package. Request schema v1 is typed using the [generated client input shape](../../crates/presentlib-node/spec.d.ts). Type imports disappear from the JS bundle.

```ts
const client = new PresentlibClient();
try {
  const result = await client.compileRequest({
    version:1,
    input:{ type:"document", document:{
      version:1, title:"Review", slides:[
        {id:"overview", children:[{kind:"h1",id:"heading",text:"Quarterly review"}]}
      ]
    }},
    outputs:["layout", "svg", "pptx"]
  });
  if (!result.ok) throw Error(JSON.stringify(result.diagnostics));
  console.log(result.layout?.slides[0]?.width);
} finally {
  client.dispose();
}
```

Worker requests can include static source maps or direct authoring. Each JSON call owns its own virtual project. For compatibility, the earlier PPTX request accepts authored content as {document}, returns Uint8Array and uses the stateful asset registry. The versioned caller can inspect both layout and native bytes without triggering a second layout pass.

For user-supplied static decks, omit script settings and request no program execution. An active script node is refused. Use the existing compile method with the isolated script setting only for explicitly scripted source projects. A script worker expands the source under its own resource controls. The compiler worker receives already structured content and emits. Crash recovery recreates the compiler, then restores the existing session's user files. New wire requests do not mutate the preview session. UI code still owns the download name, object URL, disposal and stale-preview handling.

The static wasm-bindgen API retains legacy one-shot functions. The compiler object provides compileRequest with a JSON string returning JSON text, compileDocument with document JSON returning a Uint8Array, and sdkInfo for discovery. Use a worker even when a direct static call is possible. The normal UI entry remains the supported way to expand script-based markup. There is no browsing, network image fetch, or native file path capability in an authored document.

Build with the pinned [WASM workflow](../../scripts/build-wasm.sh). Typecheck the Playground and run its tests against the generated bindings. [The SDK test](../../playground/e2e/sdk.spec.ts) ensures a rejected capability, subsequent compilation and native text export use the same client. [The host comparison](../../examples/sdk/hosts.cjs) also checks isolated scripts and source parity. Only the release variant omits deliberate trap hooks.
