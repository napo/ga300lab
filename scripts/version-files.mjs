// SPDX-License-Identifier: AGPL-3.0-or-later
// Every file that stores the project version. The source of truth is
// app/package.json; the others repeat it because their tools read it there.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const file = (p) => join(root, p);
const json = (p) => JSON.parse(readFileSync(file(p), 'utf8'));
const writeJson = (p, data) => writeFileSync(file(p), `${JSON.stringify(data, null, 2)}\n`);
const text = (p) => readFileSync(file(p), 'utf8');

/** Crates whose version follows the project version, in each Cargo.lock. */
const LOCKS = {
  'Cargo.lock': ['icatch-ptpip', 'ga300-geo', 'ga300-cli'],
  'app/src-tauri/Cargo.lock': ['ga300lab-app', 'icatch-ptpip', 'ga300-geo'],
};
const lockPattern = (name) => new RegExp(`(name = "${name}"\\nversion = )"([^"]*)"`);

/** Section-aware: the first `version = "…"` after the given TOML header. */
const tomlPattern = (header) => new RegExp(`(\\[${header.replace(/[.[\]]/g, '\\$&')}\\][^[]*?\\nversion = )"([^"]*)"`);

export const SOURCE = 'app/package.json';

/** [where, read(), write(version)] for every copy of the version. */
export const FILES = [
  [SOURCE, () => json(SOURCE).version, (v) => writeJson(SOURCE, { ...json(SOURCE), version: v })],
  [
    'app/package-lock.json',
    () => json('app/package-lock.json').version,
    (v) => {
      const d = json('app/package-lock.json');
      d.version = v;
      d.packages[''].version = v;
      writeJson('app/package-lock.json', d);
    },
  ],
  [
    'app/src-tauri/tauri.conf.json',
    () => json('app/src-tauri/tauri.conf.json').version,
    (v) => writeJson('app/src-tauri/tauri.conf.json', { ...json('app/src-tauri/tauri.conf.json'), version: v }),
  ],
  ...[
    ['app/src-tauri/Cargo.toml', 'package'],
    ['Cargo.toml', 'workspace.package'],
  ].map(([p, header]) => [
    `${p} [${header}]`,
    () => text(p).match(tomlPattern(header))?.[2],
    (v) => {
      const s = text(p);
      if (!tomlPattern(header).test(s)) throw Error(`version not found in ${p} [${header}]`);
      writeFileSync(file(p), s.replace(tomlPattern(header), `$1"${v}"`));
    },
  ]),
  ...Object.entries(LOCKS).flatMap(([p, names]) =>
    names.map((name) => [
      `${p} (${name})`,
      () => (existsSync(file(p)) ? text(p).match(lockPattern(name))?.[2] : undefined),
      (v) => {
        if (!existsSync(file(p))) return;
        const s = text(p);
        if (!lockPattern(name).test(s)) throw Error(`${name} not found in ${p}`);
        writeFileSync(file(p), s.replace(lockPattern(name), `$1"${v}"`));
      },
    ]),
  ),
];

export const currentVersion = () => json(SOURCE).version;
