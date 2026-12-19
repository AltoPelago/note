// Run from the SDK directory. No workspace links or registry dependencies.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const dir = mkdtempSync(join(tmpdir(), 'note-consumer-'));
const run = (cmd, args, cwd = dir) => execFileSync(cmd, args, { cwd, stdio: 'inherit' });
const npm = (args, cwd) => run(process.execPath, [process.env.npm_execpath, ...args], cwd);
try {
  npm(['pack', '--pack-destination', dir], process.cwd());
  const tarball = join(dir, 'altopelago-note-0.1.1.tgz');
  writeFileSync(join(dir, 'package.json'), '{"type":"module","private":true}');
  npm(['install', '--offline', '--ignore-scripts', '--no-audit', '--no-fund', tarball]);
  const pkg = join(dir, 'node_modules/@altopelago/note');
  const metadata = JSON.parse(readFileSync(join(pkg, 'package.json')));
  assert.equal(metadata.name, '@altopelago/note');
  assert.equal(metadata.repository.url, 'git+https://github.com/AltoPelago/note.git');
  assert.equal(metadata.version, '0.1.1');
  assert.ok(!metadata.private);
  assert.equal(metadata.publishConfig.access, 'public');
  assert.deepEqual(readFileSync(join(pkg, 'LICENSE')), readFileSync('LICENSE'));
  const examples = ['roundtrip.ts', 'interchange.ts'];
  for (const file of examples) copyFileSync(join('examples', file), join(dir, file));
  run(process.execPath, [resolve('node_modules/typescript/bin/tsc'), '--strict', '--noEmit',
    '--module', 'NodeNext', '--target', 'ES2022', ...examples]);
  for (const file of examples) run(process.execPath, [file]);
  run(process.execPath, ['test/browser.mjs', join(pkg, 'dist')], process.cwd());
  if (process.argv[2]) copyFileSync(tarball, join(process.argv[2], 'altopelago-note-0.1.1.tgz'));
} finally {
  rmSync(dir, { recursive: true, force: true });
}
