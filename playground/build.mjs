import { mkdir, copyFile, readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('.', import.meta.url)));
await mkdir('dist/sdk/wasm', { recursive: true });
for (const file of ['sansa.html', 'sansa.css', 'sansa.js', 'index.html', 'style.css', 'app.js', 'worker.js']) {
  await copyFile(file, 'dist/' + file);
}
for (const file of ['browser.js', 'sdk.js', 'wasm/note.js', 'wasm/note_bg.wasm']) {
  await copyFile('../implementations/typescript/dist/' + file, 'dist/sdk/' + file);
}

const modules = fileURLToPath(new URL('../implementations/typescript/node_modules/', import.meta.url));
const { build } = await import(modules + 'esbuild/lib/main.js');
const license = await readFile(modules + '@altopelago/sansa/LICENSE', 'utf8');
await build({
  entryPoints: ['sansa-worker.js'], outfile: 'dist/sansa-worker.js',
  format: 'esm', bundle: true, minify: true, platform: 'browser',
  nodePaths: [modules], external: ['./sdk/browser.js'],
  banner: { js: '/* @altopelago/sansa\n' + license + '*/' },
});
