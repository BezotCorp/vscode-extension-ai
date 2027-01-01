import { readFile, writeFile } from 'node:fs/promises';
import semanticRelease from 'semantic-release';

const result = await semanticRelease({
  branches: ['main'],
  tagFormat: 'v${version}',
  dryRun: true,
  plugins: [
    '@semantic-release/commit-analyzer',
    '@semantic-release/release-notes-generator',
  ],
});

if (!result?.nextRelease) {
  console.log('No new release.');
  process.exit(0);
}

const { version, notes } = result.nextRelease;
const manifest = await readFile('package.json', 'utf8');
const parsed = JSON.parse(manifest);

if (parsed.version === version) {
  throw new Error(`Version ${version} is already prepared`);
}

const updated = manifest.replace(
  /^(\s*"version":\s*")[^"]+(")/m,
  `$1${version}$2`,
);

if (JSON.parse(updated).version !== version) {
  throw new Error('Failed to update package version');
}

if (!notes?.trim()) {
  throw new Error('Release notes are empty');
}

const changelog = await readFile('CHANGELOG.md', 'utf8');

await writeFile('package.json', updated);
await writeFile(
  'CHANGELOG.md',
  `${notes.trim()}\n\n${changelog.trimStart()}`,
);
