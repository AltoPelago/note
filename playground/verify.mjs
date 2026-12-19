import { readFile } from 'node:fs/promises';
import { checkPackages, checkReadme, checkReleases, github } from './checks.mjs';

const ref = process.env.GITHUB_SHA || 'main';
const readme = await readFile(new URL('../README.md', import.meta.url), 'utf8');
checkReadme(readme, await github('readme?ref=' + encodeURIComponent(ref), true));
await checkReleases(github);
await checkPackages();
