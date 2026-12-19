import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { chromium } from 'playwright-core';

const browser = await chromium.launch(process.env.CHROME_PATH
  ? { executablePath: process.env.CHROME_PATH } : { channel: 'chrome' });
try {
  const page = await browser.newPage();
  const files = ['browser.js', 'sdk.js', 'wasm/note.js', 'wasm/note_bg.wasm'];
  await page.route('**/*', route => {
    const path = new URL(route.request().url()).pathname.slice(1);
    if (!path) return route.fulfill({ contentType: 'text/html', body: '<title>Note</title>' });
    if (!files.includes(path)) return route.abort();
    return route.fulfill({
      contentType: path.endsWith('wasm') ? 'application/wasm' : 'text/javascript',
      body: readFileSync(join(process.argv[2] ?? 'dist', path)),
    });
  });
  await page.goto('https://note.test/');
  const cases = JSON.parse(readFileSync('../../conformance/documents.json'));
  const totals = await page.evaluate(async cases => {
    const { Note, init, NoteError } = await import('/browser.js');
    await Promise.all([init(), init()]);
    let outputs = 0, invalid = 0;
    for (const c of cases) {
      if (c.error) {
        try { Note.fromTree(c.tree); }
        catch (e) {
          if (e instanceof NoteError && e.code === c.error) {
            invalid++;
            continue;
          }
          throw e;
        }
        throw Error(c.id);
      }
      const doc = Note.fromTree(c.tree);
      for (const profile of ['performance', 'compact']) {
        const data = doc.encode(profile);
        const copy = Note.decode(data);
        const hex = Array.from(data, b => b.toString(16).padStart(2, '0')).join('');
        if (!copy.equals(doc) || copy.profile !== profile || hex !== c[profile]
          || JSON.stringify(copy.toTree()) !== JSON.stringify(c.tree)) throw Error(c.id);
        copy.dispose();
        outputs++;
      }
      doc.dispose();
    }
    const source = Note.fromAeon('answer:number = 42');
    const text = Note.fromTelex(source.toTelex());
    const binary = Note.fromFilm(text.toFilm());
    if (!binary.equals(source) || binary.toAeon() !== source.toAeon()) throw Error('interop');
    for (const doc of [source, text, binary]) doc.dispose();
    return { outputs, invalid };
  }, cases);
  assert.ok(totals.outputs > 0 && totals.invalid > 0);
  console.log(browser.version(), totals);
} finally {
  await browser.close();
}
