// SPDX-License-Identifier: AGPL-3.0-or-later
import { useState } from "react";
import { isTauri, type ConnectInfo } from "../api";
import { openExternal, setUpdateChecksEnabled, updateChecksEnabled } from "../updates";
import { APP_VERSION, releaseUrl } from "../version";
import { LANGS, useI18n, type Lang } from "../i18n";

export function AboutPage({ info }: { info: ConnectInfo | null }) {
  const { t, lang, setLang } = useI18n();
  const [checks, setChecks] = useState(updateChecksEnabled);
  const clock = info?.clock?.replace(/^(\d{4})(\d{2})(\d{2})T(\d{2})(\d{2})(\d{2}).*$/, "$3/$2/$1 $4:$5:$6");
  return (
    <main className="page about">
      <img className="about-logo" src="/icon.png" alt="" />
      <h1>GA300Lab</h1>
      <p className="muted">
        {t("about.version", { version: APP_VERSION })} ·{" "}
        <a href={releaseUrl(APP_VERSION)} onClick={(e) => { e.preventDefault(); openExternal(releaseUrl(APP_VERSION)).catch(() => {}); }}>
          {t("about.releaseNotes")}
        </a>
      </p>
      <p>{t("about.text")}</p>

      <section className="card">
        <label className="setting">
          <span className="setting-name">{t("common.language")}</span>
          <select value={lang} onChange={(e) => setLang(e.target.value as Lang)}>
            {(Object.keys(LANGS) as Lang[]).map((l) => (
              <option key={l} value={l}>
                {LANGS[l]}
              </option>
            ))}
          </select>
        </label>
        {isTauri && (
          <label className="check-row plain">
            <input
              type="checkbox"
              checked={checks}
              onChange={(e) => {
                setChecks(e.target.checked);
                setUpdateChecksEnabled(e.target.checked);
              }}
            />
            <span>{t("about.updateChecks")}</span>
          </label>
        )}
      </section>

      {info && (
        <section className="card">
          <p>{t("about.camera", { model: info.model || "GA300", firmware: info.firmware || "?" })}</p>
          {clock && <p className="muted small">{t("about.clock", { clock })}</p>}
        </section>
      )}

      <p className="muted small">{t("about.disclaimer")}</p>
      <p className="muted small">{t("about.license")}</p>
      <p className="muted small">{t("about.source", { url: "github.com/napo/GA300Lab" })}</p>
    </main>
  );
}
