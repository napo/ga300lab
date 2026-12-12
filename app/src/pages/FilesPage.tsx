// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { errorText, type Backend, type FileProgress, type LocalFile, type RemoteFile } from "../api";
import { bytes, listingDateKey } from "../format";
import { useI18n } from "../i18n";
import { MergePanel } from "./MergePanel";

interface Props {
  backend: Backend;
  recording: boolean;
}

type Filter = "all" | "video" | "photo";
type SortKey = "name" | "kind" | "size" | "date";

export function FilesPage({ backend, recording }: Props) {
  const { t } = useI18n();
  const [files, setFiles] = useState<RemoteFile[] | null>(null);
  const [local, setLocal] = useState<Record<string, number>>({});
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<{ key: SortKey; asc: boolean }>({ key: "name", asc: false });
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [section, setSection] = useState<"camera" | "merge">("camera");

  // Download queue.
  const [current, setCurrent] = useState<string | null>(null);
  const [queue, setQueue] = useState<{ i: number; n: number } | null>(null);
  const [progress, setProgress] = useState<FileProgress | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const stopQueue = useRef(false);

  // Delete.
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [deleting, setDeleting] = useState(false);

  const busy = current !== null || deleting;

  const loadLocal = useCallback(async () => {
    try {
      const l: LocalFile[] = await backend.localFiles();
      setLocal(Object.fromEntries(l.map((f) => [f.name, f.size])));
    } catch {
      /* the mark is optional */
    }
  }, [backend]);

  const load = useCallback(async () => {
    setError(null);
    setLoading(true);
    try {
      setFiles(await backend.filesList());
      setSelected(new Set());
    } catch (e) {
      setError(errorText(e));
    } finally {
      setLoading(false);
    }
    loadLocal();
  }, [backend, loadLocal]);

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

  const rows = useMemo(() => {
    const list = (files ?? []).filter((f) => filter === "all" || f.kind === filter);
    const dir = sort.asc ? 1 : -1;
    return [...list].sort((a, b) => {
      const c =
        sort.key === "size"
          ? a.size - b.size
          : sort.key === "kind"
            ? a.kind.localeCompare(b.kind)
            : sort.key === "date"
              ? listingDateKey(a.date) - listingDateKey(b.date)
              : a.name.localeCompare(b.name);
      return c * dir || a.name.localeCompare(b.name);
    });
  }, [files, filter, sort]);

  const chosen = rows.filter((f) => selected.has(f.path));
  const chosenSize = chosen.reduce((n, f) => n + f.size, 0);
  const allChosen = rows.length > 0 && chosen.length === rows.length;

  const toggle = (path: string) =>
    setSelected((s) => {
      const x = new Set(s);
      if (x.has(path)) x.delete(path);
      else x.add(path);
      return x;
    });
  const toggleAll = () => setSelected(allChosen ? new Set() : new Set(rows.map((f) => f.path)));
  const sortBy = (key: SortKey) => setSort((s) => (s.key === key ? { key, asc: !s.asc } : { key, asc: true }));
  const arrow = (key: SortKey) => (sort.key === key ? (sort.asc ? " ▲" : " ▼") : "");

  const status = (f: RemoteFile) => {
    const have = local[f.name];
    if (have === undefined) return "";
    return have === f.size ? `✓ ${t("files.downloaded")}` : t("files.partial");
  };

  const downloadChosen = async () => {
    const list = [...chosen];
    stopQueue.current = false;
    setError(null);
    setNote(null);
    for (let i = 0; i < list.length; i++) {
      if (stopQueue.current) break;
      const f = list[i];
      setQueue({ i: i + 1, n: list.length });
      setCurrent(f.path);
      setProgress(null);
      try {
        await backend.fileDownload(f.path);
      } catch (e) {
        const msg = errorText(e);
        if (msg === "cancelled") setNote(t("files.cancelled"));
        else setError(`${f.name}: ${msg}`);
        break;
      }
    }
    setCurrent(null);
    setQueue(null);
    setProgress(null);
    loadLocal();
  };

  const cancelDownloads = () => {
    stopQueue.current = true;
    backend.fileCancel();
  };

  const deleteChosen = async () => {
    setConfirmDelete(false);
    setDeleting(true);
    setError(null);
    setNote(null);
    const paths = chosen.map((f) => f.path);
    try {
      const results = await backend.filesDelete(paths);
      const ok = new Set(results.filter((r) => !r.error).map((r) => r.path));
      const failed = results.filter((r) => r.error);
      setFiles((l) => l?.filter((f) => !ok.has(f.path)) ?? null);
      setSelected((s) => new Set([...s].filter((p) => !ok.has(p))));
      if (failed.length > 0) {
        setError(t("files.deleteFailed", { n: failed.length, first: failed[0].error ?? "" }));
      } else {
        setNote(t("files.deleted", { n: ok.size }));
      }
    } catch (e) {
      setError(errorText(e));
    } finally {
      setDeleting(false);
    }
  };

  const pct = progress && progress.total > 0 ? (progress.done / progress.total) * 100 : 0;

  return (
    <main className="page files">
      <h1>{t("files.title")}</h1>
      <div className="file-filter">
        <button className={`btn small ${section === "camera" ? "active" : ""}`} onClick={() => setSection("camera")}>
          {t("files.sectionCamera")}
        </button>
        <button className={`btn small ${section === "merge" ? "active" : ""}`} onClick={() => setSection("merge")}>
          {t("files.sectionMerge")}
        </button>
      </div>
      {section === "merge" ? (
        <MergePanel backend={backend} />
      ) : recording ? (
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
            <button className="btn small ghost" onClick={load} disabled={loading || busy}>
              {t("files.refresh")}
            </button>
          </div>
          {error && <p className="error">{error}</p>}
          {note && <p className="muted">{note}</p>}
          {loading && !files && <p className="muted">{t("files.loading")}</p>}
          {files && rows.length === 0 && !loading && <p className="muted">{t("files.empty")}</p>}

          {rows.length > 0 && (
            <div className="card file-table-card">
              <table className="file-table">
                <thead>
                  <tr>
                    <th className="c-check">
                      <input type="checkbox" checked={allChosen} onChange={toggleAll} disabled={busy} aria-label={t("files.selectAll")} />
                    </th>
                    <th onClick={() => sortBy("name")}>{t("files.col.name")}{arrow("name")}</th>
                    <th className="c-kind" onClick={() => sortBy("kind")}>{t("files.col.type")}{arrow("kind")}</th>
                    <th className="c-num" onClick={() => sortBy("size")}>{t("files.col.size")}{arrow("size")}</th>
                    <th className="c-date" onClick={() => sortBy("date")}>{t("files.col.date")}{arrow("date")}</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((f) => {
                    const active = current === f.path;
                    return (
                      <tr key={f.path} className={selected.has(f.path) ? "selected" : ""} onClick={() => !busy && toggle(f.path)}>
                        <td className="c-check">
                          <input type="checkbox" checked={selected.has(f.path)} onChange={() => toggle(f.path)} onClick={(e) => e.stopPropagation()} disabled={busy} />
                        </td>
                        <td className="c-name">
                          <span className="file-name">{f.name}</span>
                          {active ? (
                            <div className="file-bar">
                              <div style={{ width: `${pct}%` }} />
                            </div>
                          ) : (
                            status(f) && <span className="file-note">{status(f)}</span>
                          )}
                        </td>
                        <td className="c-kind">{t(f.kind === "video" ? "files.kindVideo" : "files.kindPhoto")}</td>
                        <td className="c-num">{bytes(f.size)}</td>
                        <td className="c-date">{f.date}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}

          {chosen.length > 0 && (
            <div className="file-actions">
              <span className="file-selected">{t("files.selected", { n: chosen.length, size: bytes(chosenSize) })}</span>
              {current ? (
                <>
                  <span className="muted">{queue ? t("files.queue", { i: queue.i, n: queue.n }) : ""}</span>
                  <button className="btn small" onClick={cancelDownloads}>
                    {t("files.cancel")}
                  </button>
                </>
              ) : (
                <>
                  <button className="btn small primary" onClick={downloadChosen} disabled={busy}>
                    {t("files.downloadSelected")}
                  </button>
                  <button className="btn small danger" onClick={() => setConfirmDelete(true)} disabled={busy}>
                    {t("files.deleteSelected")}
                  </button>
                </>
              )}
            </div>
          )}
          <p className="muted">{t("files.help")}</p>
        </>
      )}

      {confirmDelete && (
        <div className="alert-overlay" role="alertdialog">
          <div className="alert-box">
            <div className="alert-icon">!</div>
            <p>{t("files.confirmDelete", { n: chosen.length, size: bytes(chosenSize) })}</p>
            <div className="alert-actions">
              <button className="btn" onClick={() => setConfirmDelete(false)}>
                {t("files.cancel")}
              </button>
              <button className="btn danger" onClick={deleteChosen}>
                {t("files.deleteSelected")}
              </button>
            </div>
          </div>
        </div>
      )}
    </main>
  );
}
