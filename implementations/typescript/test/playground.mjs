import assert from 'node:assert/strict';
import { lstat, readdir, readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { encode } from '../../../conformance/writer.mjs';
import { checkReadme, checkSite, checkStandalone, links, site, siteFiles } from '../../../playground/checks.mjs';
import { chromium } from 'playwright-core';

const args = process.argv.slice(2);
assert.ok(args.length === 0 || (args.length === 1 && ['--live', '--standalone'].includes(args[0])),
  'Expected no arguments, --live or --standalone');
const live = args.length === 1;
checkReadme(await readFile('../../README.md', 'utf8'));
const fixture = ext => readFile('../../conformance/interop/example.' + ext);
async function artifact() {
  // Verify the whole Pages artifact, including files the browser never requests.
  const dist = '../../playground/dist';
  const files = [];
  assert.ok((await lstat(dist)).isDirectory());
  async function inventory(prefix = '') {
    for (const entry of await readdir(dist + '/' + prefix, { withFileTypes: true })) {
      const path = prefix + entry.name;
      if (entry.isDirectory()) {
        assert.ok(siteFiles.some(file => file.startsWith(path + '/')), 'Unexpected directory: ' + path);
        await inventory(path + '/');
      } else {
        assert.ok(entry.isFile(), 'Unexpected playground entry: ' + path);
        files.push(path);
      }
    }
  }
  await inventory();
  assert.deepEqual(files.sort(), siteFiles.toSorted());
  const assets = new Map();
  for (const path of siteFiles) {
    assets.set('/note/' + path, await readFile(dist + '/' + path));
  }
  return assets;
}

const standalone = args[0] === '--standalone';
const assets = standalone ? null : await artifact();
if (standalone) {
  await checkStandalone();
} else if (live) {
  const published = new Map(assets);
  published.set('/note/', assets.get('/note/index.html'));
  await checkSite(published);
}
const server = live ? null : createServer((req, res) => {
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
  const telex = await fixture('canonical.telex');
  const film = Buffer.from((await fixture('canonical.film.hex')).toString().trim(), 'hex');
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
  // Use the independent conformance writer even without a local SDK build.
  const text = 'a'.repeat(1048526);
  const smallFile = encode([1, null, [[4, 'x', null, null, [], [12, text]]]], 2);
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
  await page.click('.query-link');
  const waitQuery = () => page.waitForFunction(() => {
    const text = document.querySelector('#message')?.textContent;
    return text && text !== 'Reading…';
  });
  await waitQuery();
  assert.deepEqual(await page.locator('tbody td:last-child').allTextContents(), ['The Salt Road', 'Night Trains']);
  await page.click('[title="$.books[1].title"]');
  await waitQuery();
  assert.equal(await page.textContent('tbody td:last-child'), 'Drift');
  for (const width of [320, 390, 960, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    assert.ok(await page.evaluate(() => document.body.scrollWidth <= innerWidth));
  }
  await page.fill('#query', '// catalog\nfrom $.books.* select .title');
  await page.click('#run');
  await waitQuery();
  assert.deepEqual(await page.locator('tbody td:last-child').allTextContents(), ['The Salt Road', 'Drift', 'Night Trains']);
  for (const [literal, kind] of [['42', 'number'], ['"42"', 'string']]) {
    await page.fill('#query', 'from $ select ' + literal);
    await page.click('#run');
    await waitQuery();
    assert.deepEqual(await page.locator('tbody td').allTextContents(), ['$', kind, '42']);
  }
  for (const bytes of [note, compact]) {
    await open('sample.note', bytes);
    await waitQuery();
    assert.match(await page.textContent('#info'), bytes === note ? /performance/ : /compact/);
    assert.equal(await page.textContent('tbody tr:first-child'), '$.answernumber42');
    await page.fill('#query', '$.item[0]');
    await page.press('#query', 'Control+Enter');
    await waitQuery();
    assert.equal(await page.textContent('tbody td:last-child'), 'café');
  }
  await page.fill('#query', 'from x');
  await page.click('#run');
  await waitQuery();
  assert.match(await page.textContent('#message'), /select/);
  assert.equal(await page.textContent('tbody'), '');
  await page.click('#demo');
  await open('invalid.note', Buffer.from('invalid'));
  await waitQuery();
  assert.match(await page.textContent('#message'), /Cannot open/);
  assert.equal(await page.textContent('#paths'), '');
  assert.equal(await page.textContent('tbody'), '');
  await open('large.note', Buffer.alloc(65537));
  await waitQuery();
  assert.match(await page.textContent('#message'), /64 KiB/);
  assert.deepEqual(errors, []);
  console.log('Chromium', browser.version(), 'playground passed');
} finally {
  if (!live) server.close();
  await browser.close();
}
