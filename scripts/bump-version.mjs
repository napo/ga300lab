#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-or-later
// Sets the project version everywhere it is stored (app/package.json is the
// source of truth) and writes CHANGELOG.md again from docs/releases.
// Usage: node scripts/bump-version.mjs <patch|minor|major|X.Y.Z>
// The notes of the new version (docs/releases/vX.Y.Z.md, with an "## English"
// part) must exist first. Commit, tag and push are a separate step
// (docs/releases.md).
import { existsSync, readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { FILES, currentVersion, root } from './version-files.mjs';

const arg = process.argv[2];
if (!arg) throw Error('usage: bump-version.mjs <patch|minor|major|X.Y.Z>');
const current = currentVersion();
const [major, minor, patch] = current.split('.').map(Number);
const next =
  arg === 'major' ? `${major + 1}.0.0`
  : arg === 'minor' ? `${major}.${minor + 1}.0`
  : arg === 'patch' ? `${major}.${minor}.${patch + 1}`
  : /^\d+\.\d+\.\d+$/.test(arg) ? arg
  : null;
if (!next) throw Error(`invalid version "${arg}"`);

const notes = join(root, `docs/releases/v${next}.md`);
if (!existsSync(notes) || !/^#+ English\s*$/m.test(readFileSync(notes, 'utf8'))) {
  throw Error(`write docs/releases/v${next}.md first, in Italian with an "## English" part: CHANGELOG.md is made from it`);
}

for (const [, , write] of FILES) write(next);
console.log(`${current} -> ${next}`);
execFileSync(process.execPath, [join(root, 'scripts/changelog.mjs')], { stdio: 'inherit' });
execFileSync(process.execPath, [join(root, 'scripts/check-version.mjs')], { stdio: 'inherit' });
