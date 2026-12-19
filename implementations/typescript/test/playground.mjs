import assert from 'node:assert/strict';
import { lstat, readdir, readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { checkReadme, checkSite, links, site } from '../../../playground/checks.mjs';
import { chromium } from 'playwright-core';

const live = process.argv.includes('--live');
checkReadme(await readFile('../../README.md', 'utf8'));
const fixture = ext => readFile('../../conformance/interop/example.' + ext);
// Verify the whole Pages artifact, including files the browser never requests.
const dist = '../../playground/dist';
const expected = ['index.html', 'app.js', 'worker.js', 'style.css', 'sdk/browser.js',
  'sdk/sdk.js', 'sdk/wasm/note.js', 'sdk/wasm/note_bg.wasm'];
const files = [];
assert.ok((await lstat(dist)).isDirectory());
async function inventory(prefix = '') {
  for (const entry of await readdir(dist + '/' + prefix, { withFileTypes: true })) {
    const path = prefix + entry.name;
    if (entry.isDirectory()) {
      assert.ok(expected.some(file => file.startsWith(path + '/')), 'Unexpected directory: ' + path);
      await inventory(path + '/');
    } else {
      assert.ok(entry.isFile(), 'Unexpected playground entry: ' + path);
      files.push(path);
    }
  }
}
await inventory();
assert.deepEqual(files.sort(), expected.sort());
const assets = new Map();
for (const path of expected) {
  assets.set('/note/' + path, await readFile(dist + '/' + path));
}
if (live) {
  const published = new Map(assets);
  published.set('/note/', assets.get('/note/index.html'));
  await checkSite(published);
}
const server = createServer((req, res) => {
  const url = req.url === '/note/' ? '/note/index.html' : req.url;
  const data = assets.get(url);
  if (!data) return res.writeHead(404).end();
  const ext = url.split('.').pop();
  res.setHeader('Content-Type', { js: 'text/javascript', html: 'text/html', css: 'text/css',
    wasm: 'application/wasm' }[ext]);
  res.end(data);
});
const browser = await chromium.launch(process.env.CHROME_PATH
  ? { executablePath: process.env.CHROME_PATH } : { channel: 'chrome' });
try {
  if (!live) await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const origin = live ? new URL(site).origin : 'http://127.0.0.1:' + server.address().port;
  const page = await browser.newPage({ permissions: ['clipboard-read', 'clipboard-write'] });
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  page.on('request', req => {
    if (!req.url().startsWith(origin + '/note/') && !req.url().startsWith('blob:')) errors.push(req.url());
  });
  page.setDefaultTimeout(live ? 20000 : 6000);
  const ready = () => page.waitForSelector('#save:enabled');
  const tab = key => page.click('[data-target="' + key + '"]');
  const open = (name, buffer) => page.setInputFiles('#file', { name, buffer, mimeType: 'application/octet-stream' });
  async function download(ext) {
    await ready();
    const [file] = await Promise.all([page.waitForEvent('download'), page.click('#save')]);
    assert.equal(file.suggestedFilename(), 'document.' + ext);
    return readFile(await file.path());
  }
  const response = await page.goto(origin + '/note/');
  assert.equal(response.status(), 200);
  assert.equal(page.url(), origin + '/note/');
  await ready();
  assert.equal(await page.textContent('#magic'), '4e 4f 54 45 0d 0a 1a 89');
  assert.equal(await page.textContent('#version'), '1.0');
  for (const [name, href] of links) {
    const link = page.getByRole('link', { name: name + ' ↗', exact: true });
    assert.ok(await link.isVisible(), name);
    assert.equal(await link.getAttribute('href'), href);
    assert.equal(await link.getAttribute('target'), '_blank');
    assert.equal(await link.getAttribute('rel'), 'noopener');
  }
  const aeon = await fixture('aeon');
  const telex = await fixture('telex');
  const film = Buffer.from((await fixture('film.hex')).toString().trim(), 'hex');
  await open('input.aeon', aeon);
  const note = await download('note');
  assert.equal(note[12], 1);
  await page.click('[data-profile=compact]');
  const compact = await download('note');
  assert.equal(compact[12], 2);
  assert.equal(await page.textContent('#payload'), (compact.length - 48) + ' B');
  for (const [ext, data] of [['note', note], ['note', compact], ['telex', telex], ['film', film]]) {
    await open('input.' + ext, data);
    await ready();
    assert.equal(await page.inputValue('#format'), ext);
    await tab('telex');
    assert.deepEqual(await download('telex'), telex);
    await tab('film');
    assert.deepEqual(await download('film'), film);
    await tab('tree');
    const tree = JSON.parse(await download('json'));
    assert.deepEqual(tree[2].at(-1).at(-1), [49, '0102']);
  }
  await tab('aeon');
  assert.match((await download('aeon')).toString(), /café/);
  await page.selectOption('#example', 'precision');
  await tab('telex');
  await page.waitForSelector('.warning');
  assert.match(await page.textContent('#preview'), /lossy/);
  assert.ok(await page.isDisabled('#save'));
  await tab('note');
  await ready();
  await page.fill('#source', 'x=');
  assert.ok(await page.isDisabled('#copy'));
  await page.waitForSelector('.warning');
  assert.equal(await page.textContent('#magic'), '—');
  await open('bad.aeon', Buffer.from([255]));
  await page.waitForSelector('.warning');
  assert.match(await page.textContent('#preview'), /UTF-8/);
  await open('big.note', Buffer.alloc(65537));
  assert.match(await page.textContent('#preview'), /64 KiB/);
  await page.selectOption('#format', 'film');
  await page.fill('#source', '00g');
  await page.waitForSelector('.warning');
  assert.match(await page.textContent('#preview'), /hexadecimal/);
  await page.click('#reset');
  await page.fill('#source', 'x=1');
  await page.fill('#source', 'x=2');
  await tab('aeon');
  await ready();
  await page.click('#copy');
  await page.waitForFunction(() => document.querySelector('#copy span').textContent === 'Copied');
  assert.equal(await page.evaluate(() => navigator.clipboard.readText()), '"x" = 2\n');
  for (const width of [320, 390, 960, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    assert.ok(await page.evaluate(() => document.body.scrollWidth <= innerWidth));
  }
  // The payload fits, but adding the Performance envelope exceeds 1 MiB.
  // Use the tested artifact even on a clean verification runner with no SDK build.
  const { Note, initialize } = await import('../../../playground/dist/sdk/sdk.js');
  await initialize(async () => assets.get('/note/sdk/wasm/note_bg.wasm'));
  const text = 'a'.repeat(1048526);
  const large = Note.fromTree([1, null, [[4, 'x', null, null, [], [12, text]]]]);
  const smallFile = Buffer.from(large.encode('compact'));
  large.dispose();
  await tab('note');
  await page.click('[data-profile=compact]');
  await open('large.note', smallFile);
  await page.waitForSelector('#save:enabled,.warning');
  assert.ok(await page.isEnabled('#save'));
  assert.deepEqual(await download('note'), smallFile);
  await page.click('[data-profile=performance]');
  await page.waitForSelector('.warning');
  assert.match(await page.textContent('#status'), /Valid/);
  assert.ok(await page.isDisabled('#save'));
  assert.equal(await page.textContent('#magic'), '—');
  await tab('tree');
  assert.equal(JSON.parse(await download('json'))[2][0][5][1], text);
  assert.deepEqual(errors, []);
  console.log('Chromium', browser.version(), 'playground passed');
} finally {
  if (!live) server.close();
  await browser.close();
}
