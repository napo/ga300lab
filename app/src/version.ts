// SPDX-License-Identifier: AGPL-3.0-or-later
/** App version: "version" in package.json, injected at build time (vite.config.ts). */
declare const __APP_VERSION__: string;
export const APP_VERSION: string = __APP_VERSION__;

export const REPOSITORY = "napo/ga300lab";
export const RELEASES_URL = `https://github.com/${REPOSITORY}/releases`;
export const RELEASES_API = `https://api.github.com/repos/${REPOSITORY}/releases/latest`;
export const releaseUrl = (version: string) => `${RELEASES_URL}/tag/v${version.replace(/^v/, "")}`;
