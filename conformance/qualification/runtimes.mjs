import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const implementations = new URL('../../implementations/', import.meta.url);
const sdk = new URL('typescript/', implementations);
const { chromium } = createRequire(new URL('package.json', sdk))('playwright-core');

function batch(command, args, requests) {
  return JSON.parse(execFileSync(command, args, {
    input: JSON.stringify(requests), encoding: 'utf8', maxBuffer: 16 << 20,
  }));
}

export function native(requests) {
  const manifest = fileURLToPath(new URL('interop/Cargo.toml', implementations));
  return batch('cargo', ['run', '--locked', '--quiet', '--manifest-path', manifest,
    '--example', 'qualify'], requests);
}

// Always import the current checkout's wheel, even if another version is installed.
function install(directory) {
  const cwd = new URL('python/', implementations);
  execFileSync('maturin', ['build', '--release', '--locked', '--interpreter', 'python',
    '--out', directory], { cwd, stdio: 'inherit' });
  const wheels = readdirSync(directory).filter(name => name.endsWith('.whl'));
  if (wheels.length !== 1) throw Error('Expected one fresh Note wheel');
  const site = join(directory, 'site');
  execFileSync('python', ['-m', 'pip', 'install', '--no-index', '--no-deps', '--target',
    site, join(directory, wheels[0])], { stdio: 'inherit' });
  const driver = fileURLToPath(new URL('python_driver.py', import.meta.url));
  return requests => batch('python', ['-I', '-S', driver, site], requests);
}

// Passed to Playwright as well as invoked in Node. No captured module state.
async function wasm({ url, requests }) {
  const { init, Note, NoteError, decodeWire } = await import(url);
  await init();
  const hex = data => Array.from(data, n => n.toString(16).padStart(2, '0')).join('');
  const bytes = s => Uint8Array.from(s.match(/../g) ?? [], pair => parseInt(pair, 16));
  const readers = { note: Note.decode, aeon: Note.fromAeon, telex: Note.fromTelex, film: Note.fromFilm };
  const profile = { performance: 1, compact: 2 };
  function capture(fn) {
    try { return fn(); }
    catch (e) {
      if (!(e instanceof NoteError)) throw e;
      return { error: e.code };
    }
  }
  return requests.map(q => capture(() => {
    const limits = q.limited ? { records: 0 } : {};
    if (q.format === 'wire') {
      const doc = decodeWire(bytes(q.input), limits);
      return { profile: profile[doc.profile], tree: doc.tree };
    }
    const input = ['note', 'film'].includes(q.format) ? bytes(q.input) : q.input;
    const doc = readers[q.format](input, limits);
    try {
      if (q.readOnly) return { accepted: true };
      const result = { profile: profile[doc.profile], tree: doc.toTree(),
        performance: hex(doc.encode('performance')), compact: hex(doc.encode('compact')) };
      if (q.export) {
        result.aeon = capture(() => doc.toAeon());
        result.telex = capture(() => doc.toTelex());
        result.film = capture(() => hex(doc.toFilm()));
      }
      return result;
    } finally {
      doc.dispose();
    }
  }));
}

export async function withRuntimes(run) {
  const directory = mkdtempSync(join(tmpdir(), 'note-qualification-'));
  let browser;
  try {
    const python = install(directory);
    browser = await chromium.launch(process.env.CHROME_PATH
      ? { executablePath: process.env.CHROME_PATH } : { channel: 'chrome' });
    const page = await browser.newPage();
    await page.route('**/*', route => {
      const path = new URL(route.request().url()).pathname.slice(1);
      if (!path) return route.fulfill({ contentType: 'text/html', body: '<title>Qualification</title>' });
      if (!['browser.js', 'sdk.js', 'wasm/note.js', 'wasm/note_bg.wasm'].includes(path)) return route.abort();
      return route.fulfill({
        contentType: path.endsWith('.wasm') ? 'application/wasm' : 'text/javascript',
        body: readFileSync(new URL('dist/' + path, sdk)),
      });
    });
    await page.goto('https://note.test/');
    const version = cmd => execFileSync(cmd, ['--version'], { encoding: 'utf8' }).trim();
    console.log(version('rustc'), version('python'), 'Node', process.version, 'Chromium', browser.version());
    await run({
      rust: native,
      python,
      node: requests => wasm({ url: new URL('dist/index.js', sdk).href, requests }),
      chromium: requests => page.evaluate(wasm, { url: '/browser.js', requests }),
    });
  } finally {
    await browser?.close();
    rmSync(directory, { recursive: true, force: true });
  }
}
