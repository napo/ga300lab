// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useState } from "react";
import { errorText, findCamera, guessHost, isTauri } from "../api";
import { useI18n } from "../i18n";

interface Props {
  initialHost: string;
  onConnect: (host: string, syncClock: boolean, demo: boolean) => Promise<void>;
}

export function ConnectPage({ initialHost, onConnect }: Props) {
  const { t } = useI18n();
  const [host, setHost] = useState(initialHost);
  const [sync, setSync] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [searching, setSearching] = useState(false);
  const [searchNote, setSearchNote] = useState<string | null>(null);
  const [edited, setEdited] = useState(false);

  // Suggest the likely address of the camera's network (sends nothing).
  useEffect(() => {
    guessHost(initialHost).then((h) => setHost((cur) => (edited ? cur : h)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const search = async (scan: boolean) => {
    setSearching(true);
    setSearchNote(null);
    setError(null);
    try {
      const found = await findCamera(scan);
      if (found.length > 0) {
        setHost(found[0]);
        setEdited(true);
        setSearchNote(t("connect.found", { address: found.join(", ") }));
      } else {
        setSearchNote(t(scan ? "connect.notFoundScan" : "connect.notFound"));
      }
    } catch (e) {
      setSearchNote(errorText(e));
    } finally {
      setSearching(false);
    }
  };

  const go = async (demo: boolean) => {
    setBusy(true);
    setError(null);
    try {
      await onConnect(host.trim(), sync, demo);
    } catch (e) {
      setError(t("connect.failed", { error: errorText(e) }));
    } finally {
      setBusy(false);
    }
  };

  return (
    <main className="page connect">
      <img className="connect-logo" src="/icon.png" alt="" />
      <h1>{t("connect.title")}</h1>
      <p className="muted">{t("connect.help")}</p>

      <form
        className="card form"
        onSubmit={(e) => {
          e.preventDefault();
          go(false);
        }}
      >
        <label>
          <span>{t("connect.address")}</span>
          <input value={host} onChange={(e) => { setHost(e.target.value); setEdited(true); }} inputMode="url" autoComplete="off" />
        </label>
        <label className="check">
          <input type="checkbox" checked={sync} onChange={(e) => setSync(e.target.checked)} />
          <span>{t("connect.syncClock")}</span>
        </label>
        <button className="btn primary" type="submit" disabled={busy || !isTauri || !host.trim()}>
          {busy ? t("connect.connecting") : t("connect.button")}
        </button>
        {error && <p className="error">{error}</p>}
        {isTauri && (
          <>
            <button type="button" className="btn ghost" onClick={() => search(false)} disabled={busy || searching}>
              {searching ? t("connect.searching") : t("connect.search")}
            </button>
            {searchNote && <p className="muted">{searchNote}</p>}
            {searchNote === t("connect.notFound") && (
              <button type="button" className="btn small ghost" onClick={() => search(true)} disabled={searching}>
                {t("connect.scan")}
              </button>
            )}
          </>
        )}
      </form>

      <button className="btn ghost" onClick={() => go(true)} disabled={busy}>
        {t("connect.demo")}
      </button>
    </main>
  );
}
