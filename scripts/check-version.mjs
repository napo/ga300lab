#!/usr/bin/env node
// SPDX-License-Identifier: AGPL-3.0-or-later
// Fails unless every file carries the same version and, when given, the tag
// matches it (vX.Y.Z). Usage: node scripts/check-version.mjs [tag]
import { FILES, SOURCE, currentVersion } from './version-files.mjs';

const expected = currentVersion();
const wrong = FILES.map(([where, read]) => [where, read()]).filter(([, v]) => v !== expected);
const tag = process.argv[2];
if (tag && tag !== `v${expected}`) wrong.push([`tag ${tag}`, tag]);
if (wrong.length) {
  console.error(`Version mismatch (${SOURCE}: ${expected}):`);
  for (const [where, v] of wrong) console.error(`  ${where}: ${v}`);
  console.error('Fix with: node scripts/bump-version.mjs <X.Y.Z>');
  process.exit(1);
}
console.log(`Version ${expected}${tag ? ` matches ${tag}` : ''} in ${FILES.length} places`);
