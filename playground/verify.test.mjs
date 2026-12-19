import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import test from 'node:test';
import { anchors, archive, checkPackages, checkReadme, checkReleases, checkSite, checkStandalone, site } from './checks.mjs';

test('README destinations belong to the right labels', async () => {
  const readme = await readFile(new URL('../README.md', import.meta.url), 'utf8');
  checkReadme(readme);
  const html = readme.replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2">$1</a>');
  checkReadme(readme, html);
  const link = '<a href="' + site + '">Open the Note playground</a>';
  for (const hidden of ['', '<code>[Open the Note playground](' + site + ')</code>']) {
    assert.throws(() => checkReadme(readme, html.replace(link, hidden)), /Missing rendered/);
  }
  assert.deepEqual(anchors('label](' + site + ')'), []);
  assert.deepEqual(anchors('<a href="' + site + '" rel="nofollow">label</a>'), [[site, 'label']]);
  const swapped = readme.replace(/crates\/(altopelago-note-)(core|interop)/g,
    (_, prefix, name) => 'crates/' + prefix + (name === 'core' ? 'interop' : 'core'));
  assert.throws(() => checkReadme(swapped), /incorrect README link/);
});

test('rendered labels must match through the closing anchor', () => {
  const label = content => anchors('<a href="' + site + '">' + content + '</a>');
  assert.deepEqual(label('Rust core'), [[site, 'Rust core']]);
  assert.deepEqual(label('<code>Rust core</code>'), [[site, 'Rust core']]);
  assert.deepEqual(label('<code>Rust core</code> 0.1.0'), []);
  assert.deepEqual(label('Rust core<strong> 0.1.0</strong>'), []);
});

test('retry the entire snapshot if a CDN edge still serves an old asset', async () => {
  const assets = new Map([['/note/', Buffer.from('html')], ['/note/worker.js', Buffer.from('js')]]);
  const requests = [];
  await checkSite(assets, async url => {
    requests.push(url);
    return requests.length === 2 ? Buffer.from('old') : assets.get(new URL(url).pathname);
  }, 0);
  assert.deepEqual(requests, [site, site + 'worker.js', site, site + 'worker.js']);
  await assert.rejects(checkSite(assets, async () => Buffer.from('old'), 0), /differs from artifact/);
});

test('standalone verification uses tracked sources and checks every generated asset', async () => {
  const files = new Map();
  for (const file of ['sansa.html', 'sansa.css', 'sansa.js', 'index.html', 'style.css', 'app.js', 'worker.js']) {
    files.set(site + file, await readFile(new URL(file, import.meta.url)));
  }
  files.set(site, files.get(site + 'index.html'));
  for (const file of ['sansa-worker.js', 'sdk/browser.js', 'sdk/sdk.js', 'sdk/wasm/note.js']) {
    files.set(site + file, Buffer.from('export {};'));
  }
  const wasm = site + 'sdk/wasm/note_bg.wasm';
  files.set(wasm, Buffer.from('0061736d01000000', 'hex'));
  const seen = new Set();
  await checkStandalone(async url => {
    seen.add(url);
    return files.get(url);
  }, 0);
  assert.deepEqual(seen, new Set(files.keys()));

  for (const [bad, message] of [[site, /differs from artifact/], [site + 'worker.js', /differs from artifact/],
    [site + 'sansa.js', /differs from artifact/], [site + 'sansa-worker.js', /Missing JavaScript/],
    [site + 'sdk/browser.js', /Missing JavaScript/], [wasm, /Invalid WASM/]]) {
    await assert.rejects(checkStandalone(async url =>
      url === bad ? Buffer.from('<html>missing</html>') : files.get(url), 0), message);
  }
});

test('reject a different Latest release, moved tag or missing release links', async () => {
  const release = { tag_name: 'v1.0', draft: false, prerelease: false, body_html: '' };
  await assert.rejects(checkReleases(async () => ({ ...release, tag_name: 'sdk-v0.1.1' })), /v1.0/);
  await assert.rejects(checkReleases(async () => release), /Unexpected revision/);
  await assert.rejects(checkReleases(async () => ({
    ...release, sha: '4532f800658d0f9ec3937cd789ca4ee740690cdf',
  })), /release links/);
});

test('reject yanked releases, foreign archive hosts and corrupt downloads', async () => {
  const yanked = { crate: 'altopelago-note-core', num: '0.1.1', yanked: true };
  await assert.rejects(checkPackages(async () => JSON.stringify({ version: yanked })), assert.AssertionError);
  const host = 'https://static.crates.io';
  const get = async () => Buffer.from('abc');
  const hash = 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad';
  await archive(host + '/sample', host, 'sha256', hash, get);
  await assert.rejects(archive(host + '.example/file', host, 'sha256', hash, get), assert.AssertionError);
  await assert.rejects(archive(host + '/sample', host, 'sha256', '0'.repeat(64), get), /Checksum mismatch/);
});
