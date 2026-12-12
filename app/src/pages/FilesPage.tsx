// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useState } from "react";
import { errorText, type Backend, type FileProgress, type RemoteFile } from "../api";
import { bytes } from "../format";
import { useI18n } from "../i18n";

interface Props {
  backend: Backend;
  recording: boolean;
}

type Filter = "all" | "video" | "photo";

export function FilesPage({ backend, recording }: Props) {
  const { t } = useI18n();
  const [files, setFiles] = useState<RemoteFile[] | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [current, setCurrent] = useState<string | null>(null);
  const [progress, setProgress] = useState<FileProgress | null>(null);
  const [saved, setSaved] = useState<Record<string, string>>({});
  const [cancelled, setCancelled] = useState<string | null>(null);

  const load = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      setFiles(await backend.filesList());
    } catch (e) {
      setError(errorText(e));
    } finally {
      setLoading(false);
    }
  }, [backend]);

  // The camera is left alone while recording.
  useEffect(() => {
    if (!recording) load();
  }, [load, recording]);

  useEffect(() => {
    let un: (() => void) | undefined;
    let dead = false;
    backend.onFileProgress(setProgress).then((u) => (dead ? u() : (un = u)));
    return () => {
      dead = true;
      un?.();
    };
  }, [backend]);

  const download = async (f: RemoteFile) => {
    setError(null);
    setCancelled(null);
    setCurrent(f.path);
    setProgress(null);
    try {
      const path = await backend.fileDownload(f.path);
      setSaved((s) => ({ ...s, [f.path]: path }));
    } catch (e) {
      const msg = errorText(e);
      if (msg === "cancelled") setCancelled(f.path);
      else setError(`${f.name}: ${msg}`);
    } finally {
      setCurrent(null);
      setProgress(null);
    }
  };

  const shown = (files ?? []).filter((f) => filter === "all" || f.kind === filter);

  return (
    <main className="page">
      <h1>{t("files.title")}</h1>
      {recording ? (
        <p className="warn-line">{t("files.recordingLocked")}</p>
      ) : (
        <>
          <div className="file-filter">
            {(["all", "video", "photo"] as Filter[]).map((k) => (
              <button key={k} className={`btn small ${filter === k ? "active" : ""}`} onClick={() => setFilter(k)}>
                {t(k === "all" ? "files.all" : k === "video" ? "files.videos" : "files.photos")}
              </button>
            ))}
            <span className="spacer" />
            <button className="btn small ghost" onClick={load} disabled={loading || current !== null}>
              {t("files.refresh")}
            </button>
          </div>
          {error && <p className="error">{error}</p>}
          {loading && !files && <p className="muted">{t("files.loading")}</p>}
          {files && shown.length === 0 && !loading && <p className="muted">{t("files.empty")}</p>}
          {shown.length > 0 && (
            <div className="card">
              {shown.map((f) => {
                const active = current === f.path;
                const pct = active && progress && progress.total > 0 ? (progress.done / progress.total) * 100 : 0;
                return (
                  <div key={f.path} className="file-row">
                    <div className="file-main">
                      <span className="file-name">{f.name}</span>
                      <span className="file-size">{bytes(f.size)}</span>
                      {active ? (
                        <button className="btn small" onClick={() => backend.fileCancel()}>
                          {t("files.cancel")}
                        </button>
                      ) : (
                        <button className="btn small" onClick={() => download(f)} disabled={current !== null}>
                          {t("files.download")}
                        </button>
                      )}
                    </div>
                    {active && (
                      <div className="file-bar">
                        <div style={{ width: `${pct}%` }} />
                      </div>
                    )}
                    {saved[f.path] && !active && <p className="file-note">{t("files.savedTo", { path: saved[f.path] })}</p>}
                    {cancelled === f.path && !active && <p className="file-note">{t("files.cancelled")}</p>}
                  </div>
                );
              })}
            </div>
          )}
          <p className="muted">{t("files.help")}</p>
        </>
      )}
    </main>
  );
}
