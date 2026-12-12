// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useState } from "react";
import { errorText, type Backend, type Setting, type SettingValue } from "../api";
import { SETTING_GROUPS, settingName, valueLabel, type Group } from "../format";
import { useI18n } from "../i18n";

interface Props {
  backend: Backend;
  recording: boolean;
}

export function SettingsPage({ backend, recording }: Props) {
  const { t } = useI18n();
  const [settings, setSettings] = useState<Setting[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState<number | null>(null);
  const [saved, setSaved] = useState<number | null>(null);

  const load = useCallback(async () => {
    setError(null);
    try {
      setSettings(await backend.settings());
    } catch (e) {
      setError(errorText(e));
    }
  }, [backend]);

  useEffect(() => {
    load();
  }, [load]);

  const change = async (s: Setting, raw: string) => {
    // <select> gives strings: map back to the option's original type.
    const value: SettingValue = s.options.find((o) => String(o) === raw) ?? raw;
    setSaving(s.code);
    setError(null);
    try {
      const current = await backend.setSetting(s.code, value);
      setSettings((list) => list?.map((x) => (x.code === s.code ? { ...x, current } : x)) ?? null);
      setSaved(s.code);
      setTimeout(() => setSaved((c) => (c === s.code ? null : c)), 1500);
    } catch (e) {
      setError(`${settingName(t, s.code)}: ${errorText(e)}`);
    } finally {
      setSaving(null);
    }
  };

  if (!settings) {
    return (
      <main className="page">
        <h1>{t("settings.title")}</h1>
        {error ? (
          <div className="card">
            <p className="error">{error}</p>
            <button className="btn" onClick={load}>
              {t("common.retry")}
            </button>
          </div>
        ) : (
          <p className="muted">{t("settings.loading")}</p>
        )}
      </main>
    );
  }

  const byCode = new Map(settings.map((s) => [s.code, s]));

  return (
    <main className="page settings">
      <h1>{t("settings.title")}</h1>
      {recording && <p className="warn-line">{t("settings.recordingLocked")}</p>}
      {error && <p className="error">{error}</p>}
      {(Object.keys(SETTING_GROUPS) as Group[]).map((group) => {
        const items = SETTING_GROUPS[group].map((c) => byCode.get(c)).filter((s): s is Setting => !!s);
        if (items.length === 0) return null;
        return (
          <section key={group} className="card group">
            <h2>{t(`settings.group.${group}`)}</h2>
            {items.map((s) => (
              <label key={s.code} className="setting">
                <span className="setting-name">
                  {settingName(t, s.code)}
                  {saved === s.code && <span className="saved"> ✓ {t("settings.saved")}</span>}
                </span>
                <select
                  value={String(s.current)}
                  disabled={!s.writable || recording || saving !== null || s.options.length === 0}
                  onChange={(e) => change(s, e.target.value)}
                >
                  {!s.options.some((o) => String(o) === String(s.current)) && (
                    <option value={String(s.current)}>{valueLabel(t, s.code, s.current)}</option>
                  )}
                  {s.options.map((o) => (
                    <option key={String(o)} value={String(o)}>
                      {valueLabel(t, s.code, o)}
                    </option>
                  ))}
                </select>
              </label>
            ))}
          </section>
        );
      })}
    </main>
  );
}
