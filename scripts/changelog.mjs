#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-or-later
// Writes CHANGELOG.md: every version, newest first, from the English part of
// docs/releases/vX.Y.Z.md. The current version is included even before it is
// tagged. Usage: node scripts/changelog.mjs
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { currentVersion, root } from './version-files.mjs';

const file = (p) => join(root, p);
const git = (...args) => {
  try {
    return execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim();
  } catch {
    return '';
  }
};
const byVersion = (a, b) => {
  const [x, y] = [a, b].map((v) => v.slice(1).split('.').map(Number));
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
};

const current = `v${currentVersion()}`;
const tags = git('tag', '--list', 'v*').split('\n').filter((t) => /^v\d+\.\d+\.\d+$/.test(t));
const versions = [...new Set([...tags, current])].sort(byVersion).reverse();
const today = new Date().toISOString().slice(0, 10);
const dateOf = (v) => (tags.includes(v) ? git('log', '-1', '--format=%ad', '--date=short', v) : today);

function changes(version) {
  const notes = file(`docs/releases/${version}.md`);
  if (!existsSync(notes)) throw Error(`no notes for ${version}: write docs/releases/${version}.md, with an "## English" part`);
  const text = readFileSync(notes, 'utf8');
  const english = /^#+ English\s*$/m.exec(text);
  if (!english) throw Error(`docs/releases/${version}.md has no "## English" part`);
  return text.slice(english.index + english[0].length).trim().replace(/^#{2,3}\s+/gm, '#### ');
}

const lines = [
  '# Changelog',
  '',
  'What changed in each version of GA300Lab, newest first.',
  '',
  'GA300Lab is an independent open-source toolkit for the Wolfang GA300 action camera: remote control from phone or computer, file download and GPS georeferencing. Download it from the [releases](https://github.com/napo/ga300lab/releases).',
  '',
  'Version numbers: the middle number changes when something new arrives, the last one for fixes. The installed apps tell you when a new version is out.',
  '',
  'Notes in Italian and English for each version are in [docs/releases](docs/releases).',
  '',
];
for (const v of versions) lines.push(`## ${v.slice(1)} — ${dateOf(v)}`, '', changes(v), '');
writeFileSync(file('CHANGELOG.md'), `${lines.join('\n').trimEnd()}\n`);
console.log(`CHANGELOG.md: ${versions.length} versions, newest ${current}`);
