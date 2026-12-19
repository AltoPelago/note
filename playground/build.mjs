import { mkdir, copyFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';

process.chdir(fileURLToPath(new URL('.', import.meta.url)));
await mkdir('dist/sdk/wasm', { recursive: true });
for (const file of ['index.html', 'style.css', 'app.js', 'worker.js']) {
  await copyFile(file, 'dist/' + file);
}
for (const file of ['browser.js', 'sdk.js', 'wasm/note.js', 'wasm/note_bg.wasm']) {
  await copyFile('../implementations/typescript/dist/' + file, 'dist/sdk/' + file);
}
