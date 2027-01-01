const {spawnSync} = require("node:child_process");
const {join} = require("node:path");
const {createWriteStream} = require("node:fs");
const out = createWriteStream(process.argv[2], {flags:"wx"});
for (const scenario of ["basic","data"]) {
  for (const size of [1,10,50]) {
    const engines = ["native","baseline","wire","pptxgenjs"];
    for (const engine of size === 10 ? engines.reverse() : engines) {
      const result = spawnSync(process.execPath, [join(__dirname,"report.cjs"), engine, scenario, String(size), "6"], {encoding:"utf8"});
      if (result.status !== 0) throw new Error(result.stderr);
      out.write(result.stdout);
    }
  }
}
out.end();
