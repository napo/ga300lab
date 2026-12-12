// SPDX-License-Identifier: AGPL-3.0-or-later
/** Notice of a new version in the installed app: the user decides whether to update. */
import { useEffect, useState } from "react";
import { isTauri } from "./api";
import { useI18n } from "./i18n";
import {
  checkForUpdate,
  compareVersions,
  installUpdate,
  openExternal,
  swapLastVersion,
  updateChecksEnabled,
  type UpdateInfo,
} from "./updates";
import { APP_VERSION, releaseUrl } from "./version";

export function UpdateNotice() {
  const { t } = useI18n();
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [state, setState] = useState<"idle" | "installing" | "error">("idle");
  const [progress, setProgress] = useState<number | null>(null);
  const [dismissed, setDismissed] = useState(false);
  // First start after an update: say so once.
  const [updated, setUpdated] = useState(() => {
    const previous = swapLastVersion(APP_VERSION);
    return isTauri && previous !== null && compareVersions(APP_VERSION, previous) > 0;
  });

  useEffect(() => {
    if (!updateChecksEnabled()) return;
    let active = true;
    // Offline, or on the camera's Wi-Fi (no internet): silently nothing.
    checkForUpdate(APP_VERSION)
      .then((found) => active && setUpdate(found))
      .catch(() => {});
    return () => {
      active = false;
    };
  }, []);

  if (updated) {
    return (
      <div className="update" role="status">
        <p>
          <strong>{t("update.updated", { version: APP_VERSION })}</strong>
        </p>
        <div className="update-actions">
          <button className="btn small" onClick={() => openExternal(releaseUrl(APP_VERSION)).catch(() => {})}>
            {t("update.whatsNew")}
          </button>
          <button className="btn small ghost" onClick={() => setUpdated(false)}>
            {t("common.ok")}
          </button>
        </div>
      </div>
    );
  }
  if (!update || dismissed) return null;

  const install = async () => {
    if (update.kind === "mobile") {
      await openExternal(update.url).catch(() => setState("error"));
      return;
    }
    setState("installing");
    try {
      await installUpdate(update, setProgress);
    } catch {
      setState("error");
    }
  };

  const busy = state === "installing";
  return (
    <div className="update" role="status">
      <p>
        <strong>{t("update.available", { version: update.version })}</strong>{" "}
        {t("update.installed", { version: APP_VERSION })}
        {busy &&
          ` ${progress === null ? t("update.downloading") : progress < 1 ? t("update.progress", { n: Math.round(progress * 100) }) : t("update.installing")}`}
        {state === "error" && ` ${t("update.failed")}`}
        {update.kind === "mobile" && state !== "error" && ` ${t("update.mobileHint")}`}
      </p>
      <div className="update-actions">
        <button className="btn small primary" disabled={busy} onClick={install}>
          {update.kind === "mobile" ? t("update.download") : t("update.now")}
        </button>
        <button className="btn small ghost" disabled={busy} onClick={() => setDismissed(true)}>
          {t("update.later")}
        </button>
      </div>
    </div>
  );
}
