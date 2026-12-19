import { readFile } from 'node:fs/promises';
import { checkPackages, checkReadme, checkReleases, github } from './checks.mjs';

checkReadme(await readFile(new URL('../README.md', import.meta.url), 'utf8'));
await checkReleases(github);
await checkPackages();
