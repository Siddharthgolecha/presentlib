const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const source = fs.readFileSync('docs-assets/download/download.js', 'utf8');
async function page(ua, assets, fail = false) {
  const elements = Object.fromEntries(['platform', 'arch', 'status', 'instructions'].map(id => [id, {value: '', textContent: '', innerHTML: '', addEventListener(type, fn) { this.change = fn; }}]));
  const fetch = async () => { if (fail) throw Error('offline'); return {ok: true, json: async () => ({tag_name: 'v1.2.3', assets: assets.map(name => ({name}))})}; };
  for (const id of ['primary', 'action', 'install', 'verify', 'choices', 'files']) elements[id] = {addEventListener() {}};
  elements.instructions.querySelector = () => null;
  vm.runInNewContext(source, {document: {getElementById: id => elements[id], querySelectorAll: () => []}, navigator: {userAgent: ua}, fetch, encodeURIComponent});
  await new Promise(resolve => setImmediate(resolve));
  return elements;
}
test('Windows detects OS and links the installer from the latest release', async () => {
  const e = await page('Windows NT 10.0; Win64; x64', ['presentlib-x86_64-pc-windows-gnu-setup.exe']);
  assert.equal(e.platform.value, 'windows'); assert.equal(e.arch.value, 'x64');
  assert.match(e.instructions.innerHTML, /v1\.2\.3\/presentlib-x86_64-pc-windows-gnu-setup.exe/);
  assert.match(e.instructions.innerHTML, /new PowerShell/);
});
test('macOS asks for processor and allows manual selection', async () => {
  const e = await page('Macintosh; Intel Mac OS X', ['presentlib-aarch64-apple-darwin.pkg']);
  assert.equal(e.platform.value, 'mac'); assert.equal(e.arch.value, '');
  e.arch.value = 'arm64'; e.arch.change(); assert.match(e.instructions.innerHTML, /aarch64-apple-darwin.pkg/);
});
test('Linux packages and missing assets are reported', async () => {
  const e = await page('Linux aarch64', ['presentlib-aarch64-linux-gnu.deb']);
  assert.match(e.instructions.innerHTML, /presentlib-aarch64-linux-gnu.deb/);
  assert.match(e.instructions.innerHTML, /Download .rpm is not available/);
  assert.doesNotMatch(e.instructions.innerHTML, /sudo dnf/);
});
test('Windows uses the portable build for releases predating setup', async () => {
  const e = await page('Windows Win64', ['presentlib-x86_64-pc-windows-gnu.zip']);
  assert.match(e.instructions.innerHTML, /Download Windows ZIP/);
  assert.match(e.instructions.innerHTML, /Extract the ZIP/);
});
test('offline failure keeps platform selection and points to releases', async () => {
  const e = await page('unknown', [], true);
  assert.match(e.status.textContent, /Could not load/);
  e.platform.value = 'mac'; e.platform.change(); assert.match(e.instructions.innerHTML, /brew install/);
});
test('the main Windows action targets a release file and prefers setup over ZIP', async () => {
  const zip = 'presentlib-x86_64-pc-windows-gnu.zip';
  const setup = 'presentlib-x86_64-pc-windows-gnu-setup.exe';
  for (const assets of [[zip], [zip, setup]]) {
    const e = await page('Windows Win64', assets);
    assert.ok(e.primary.href.endsWith('/' + assets.at(-1)));
  }
});
