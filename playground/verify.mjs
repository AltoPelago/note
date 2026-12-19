import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { setTimeout as sleep } from 'node:timers/promises';

export const site = 'https://altopelago.github.io/note/';
const repo = 'https://github.com/AltoPelago/note';
// These identify published releases, independent of any SDK under development.
const standard = 'v1.0';
const version = '0.1.1';
const sdk = 'sdk-v' + version;
const spec = repo + '/blob/' + standard + '/specifications/';
const standardURL = repo + '/releases/tag/' + standard;
const sdkURL = repo + '/releases/tag/' + sdk;
const crates = ['altopelago-note-core', 'altopelago-note-interop'];
const packages = [
  ...crates.map(name => 'https://crates.io/crates/' + name + '/' + version),
  'https://www.npmjs.com/package/@altopelago/note/v/' + version,
  'https://pypi.org/project/altopelago-note/' + version + '/',
];
export const links = [
  ['Specification', spec + 'note.md'],
  ['GitHub', repo],
  ['Note 1.0 file standard', standardURL],
  ['SDK ' + version + ' release', sdkURL],
  ['Rust core', packages[0]],
  ['Rust adapters', packages[1]],
  ['TypeScript + WASM', packages[2]],
  ['Python', packages[3]],
];

export function checkReadme(markdown) {
  const labels = ['Open the Note playground', 'Note 1.0 file standard', 'SDK ' + version,
    ...crates, '@altopelago/note', 'altopelago-note'];
  const destinations = [site, standardURL, sdkURL, ...packages];
  for (const [i, label] of labels.entries()) {
    assert.ok(markdown.includes('[' + label + '](' + destinations[i] + ')'),
      'Missing or incorrect README link: ' + label);
  }
}

async function retry(operation, attempts, delay) {
  for (let i = 1; ; i++) {
    try {
      return await operation();
    } catch (error) {
      if (i >= attempts) throw error;
      console.warn('Retrying:', error.message);
      await sleep(delay);
    }
  }
}

async function bytes(url, headers = {}) {
  const response = await fetch(url, {
    headers: { 'user-agent': 'Note release verification (' + repo + ')', ...headers },
    redirect: 'error', signal: AbortSignal.timeout(15000),
  });
  if (response.status !== 200) throw new Error(url + ': HTTP ' + response.status);
  const chunks = [];
  let size = 0;
  for await (const chunk of response.body) {
    size += chunk.length;
    assert.ok(size <= 8 * 1024 * 1024, 'Response too large: ' + url);
    chunks.push(chunk);
  }
  return Buffer.concat(chunks);
}

export async function checkSite(assets, get = bytes, delay = 15000) {
  await retry(async () => {
    for (const [path, expected] of assets) {
      const url = new URL(path, site).href;
      const body = await get(url);
      assert.ok(expected.equals(body), 'Deployment differs from artifact: ' + url);
    }
  }, 9, delay);
  console.log('Matched all', assets.size, 'Pages files');
}

const releases = [
  [standard, '4532f800658d0f9ec3937cd789ca4ee740690cdf', [50476524426]],
  [sdk, 'dc722f9b9fe3dedc6b0aca799318e609e0d6ccdd', [50486657698, 50486657754]],
];
const specs = ['1.0.md', 'note.md', 'document.md', 'interoperability.md', 'compatibility.md', '1.0.sha256'];

export async function checkReleases(api) {
  assert.equal((await api('releases/latest')).tag_name, standard);
  for (const [tag, sha, runs] of releases) {
    const release = await api('releases/tags/' + tag);
    assert.equal(release.tag_name, tag);
    assert.equal(release.draft, false);
    assert.equal(release.prerelease, false);
    assert.equal((await api('commits/' + tag)).sha, sha, 'Unexpected revision for ' + tag);
    const evidence = runs.map(id => repo + '/actions/runs/' + id);
    const commit = repo + '/commit/' + sha;
    const expected = tag === sdk
      ? [spec + '1.0.md', ...packages, ...evidence, commit]
      : [sdkURL, ...specs.slice(0, -1).map(name => spec + name),
        repo + '/tree/' + standard + '/conformance', ...evidence, commit, spec + specs.at(-1)];
    const actual = Array.from(release.body.matchAll(/\]\(([^)]+)\)/g), match => match[1]);
    assert.deepEqual(actual, expected, tag + ' release links');
    for (const id of runs) {
      const run = await api('actions/runs/' + id);
      assert.equal(run.head_sha, sha);
      assert.equal(run.conclusion, 'success');
    }
    console.log('Verified', tag, sha, 'and', actual.length, 'release links');
  }
  for (const name of [...specs.map(file => 'specifications/' + file), 'conformance']) {
    await api('contents/' + name + '?ref=' + standard);
  }
}

export async function archive(url, origin, algorithm, digest, get) {
  assert.equal(new URL(url).origin, origin);
  const data = await get(url);
  const actual = createHash(algorithm).update(data).digest(algorithm === 'sha512' ? 'base64' : 'hex');
  assert.equal(actual, digest, 'Checksum mismatch: ' + url);
  console.log('Verified', url);
}

export async function checkPackages(get = url => retry(() => bytes(url), 3, 3000)) {
  const json = async url => JSON.parse(await get(url));
  for (const name of crates) {
    const { version: release } = await json('https://crates.io/api/v1/crates/' + name + '/' + version);
    assert.equal(release.crate, name);
    assert.equal(release.num, version);
    assert.equal(release.yanked, false);
    const origin = 'https://static.crates.io';
    await archive(origin + '/crates/' + name + '/' + name + '-' + version + '.crate',
      origin, 'sha256', release.checksum, get);
  }
  const npm = await json('https://registry.npmjs.org/@altopelago%2fnote/' + version);
  assert.equal(npm.name, '@altopelago/note');
  assert.equal(npm.version, version);
  assert.ok(npm.dist.integrity.startsWith('sha512-'));
  await archive(npm.dist.tarball, 'https://registry.npmjs.org', 'sha512', npm.dist.integrity.slice(7), get);

  const python = await json('https://pypi.org/pypi/altopelago-note/' + version + '/json');
  assert.equal(python.info.name, 'altopelago-note');
  assert.equal(python.info.version, version);
  assert.equal(python.urls.length, 4);
  assert.equal(new Set(python.urls.map(file => file.url)).size, 4);
  assert.equal(python.urls.filter(file => file.packagetype === 'sdist').length, 1);
  assert.equal(python.urls.filter(file => file.packagetype === 'bdist_wheel').length, 3);
  for (const file of python.urls) {
    assert.equal(file.yanked, false);
    await archive(file.url, 'https://files.pythonhosted.org', 'sha256', file.digests.sha256, get);
  }
}

if (import.meta.main) {
  checkReadme(await readFile(new URL('../README.md', import.meta.url), 'utf8'));
  const api = path => retry(async () => {
    const headers = process.env.GH_TOKEN ? { authorization: 'Bearer ' + process.env.GH_TOKEN } : {};
    return JSON.parse(await bytes('https://api.github.com/repos/AltoPelago/note/' + path, headers));
  }, 3, 3000);
  await checkReleases(api);
  await checkPackages();
}
