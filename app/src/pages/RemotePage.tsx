// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useRef, useState } from "react";
import { errorText, MODE, type Backend, type Status } from "../api";
import { bytes, duration } from "../format";
import { useI18n } from "../i18n";
import { LiveView } from "./LivePage";

interface Props {
  backend: Backend;
  status: Status | null;
  recordingSince: number | null;
  joinedRecording: boolean;
  onStart: () => Promise<void>;
  onStop: () => Promise<void>;
  onRefresh: () => Promise<void>;
}

const PREVIEW_KEY = "ga300lab.showPreview";
function loadShowPreview(): boolean {
  try {
    return localStorage.getItem(PREVIEW_KEY) !== "0";
  } catch {
    return true;
  }
}

const CONFIRM_MS = 3000;
const LOW_SPACE = 2e9;

export function RemotePage({ backend, status, recordingSince, joinedRecording, onStart, onStop, onRefresh }: Props) {
  const { t } = useI18n();
  const [busy, setBusy] = useState(false);
  const [confirmStop, setConfirmStop] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [now, setNow] = useState(Date.now());
  const confirmTimer = useRef<number | undefined>(undefined);
  // With the picture visible, the record button shrinks so that everything
  // fits on one screen; hiding the picture also stops the stream.
  const [showPreview, setShowPreview] = useState(loadShowPreview);
  const togglePreview = () =>
    setShowPreview((v) => {
      try {
        localStorage.setItem(PREVIEW_KEY, v ? "0" : "1");
      } catch {
        /* storage unavailable */
      }
      return !v;
    });

  const recording = status?.recording ?? false;
  const photoMode = status?.mode === MODE.PHOTO;

  useEffect(() => {
    if (!recording) return;
    const id = setInterval(() => setNow(Date.now()), 500);
    return () => clearInterval(id);
  }, [recording]);

  useEffect(() => {
    if (!toast) return;
    const id = setTimeout(() => setToast(null), 2500);
    return () => clearTimeout(id);
  }, [toast]);

  const run = async (f: () => Promise<unknown>, done?: string) => {
    setBusy(true);
    try {
      await f();
      if (done) setToast(done);
    } catch (e) {
      setToast(errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const onMain = () => {
    if (busy || !status) return;
    if (photoMode) return run(async () => {
      await backend.capture();
      await onRefresh();
    }, t("remote.photoTaken"));
    if (!recording) return run(onStart);
    // Stopping by mistake during a match is costly: ask for a second tap.
    if (!confirmStop) {
      setConfirmStop(true);
      clearTimeout(confirmTimer.current);
      confirmTimer.current = window.setTimeout(() => setConfirmStop(false), CONFIRM_MS);
      return;
    }
    setConfirmStop(false);
    clearTimeout(confirmTimer.current);
    return run(onStop);
  };

  const switchMode = (target: "video" | "photo") =>
    run(async () => {
      await backend.setMode(target);
      await onRefresh();
    });

  const elapsed = recordingSince ? (now - recordingSince) / 1000 : 0;
  const battery = status?.battery;
  const externalPower = battery === 255;
  const lowBattery = battery !== null && battery !== undefined && battery <= 33 && !externalPower;
  const lowSpace = status?.freeBytes != null && status.freeBytes < LOW_SPACE;

  let title: string;
  let hint: string;
  if (recording) {
    title = t("remote.recording");
    hint = confirmStop ? t("remote.confirmStop") : t("remote.tapToStop");
  } else if (photoMode) {
    title = t("remote.photoReady");
    hint = t("remote.tapToShoot");
  } else {
    title = t("remote.ready");
    hint = t("remote.tapToStart");
  }

  return (
    <main className={`page remote ${showPreview ? "dense" : ""}`}>
      <div className="remote-top">
      <div className="segmented" role="tablist">
        <button
          className={!photoMode ? "active" : ""}
          disabled={busy || recording || !status}
          onClick={() => switchMode("video")}
        >
          {t("remote.video")}
        </button>
        <button
          className={photoMode ? "active" : ""}
          disabled={busy || recording || !status}
          onClick={() => switchMode("photo")}
        >
          {t("remote.photo")}
        </button>
      </div>
      <button className="btn small ghost" onClick={togglePreview}>
        {showPreview ? t("remote.hidePreview") : t("remote.showPreview")}
      </button>
      </div>

      {showPreview && <LiveView backend={backend} compact />}

      <div className="rec-row">
      <button
        className={`rec-button ${recording ? "recording" : ""} ${photoMode ? "photo" : ""} ${confirmStop ? "confirm" : ""}`}
        onClick={onMain}
        disabled={busy || !status}
        aria-label={hint}
      >
        <span className="rec-inner">
          <span className="rec-icon" />
          {recording && !showPreview && <span className="rec-timer">{duration(elapsed)}</span>}
        </span>
      </button>

      <div className="rec-text">
        <h2 className={`state-title ${recording ? "is-recording" : ""}`}>
          {title}
          {recording && showPreview && <span className="rec-timer small"> {duration(elapsed)}</span>}
        </h2>
        <p className={`hint ${confirmStop ? "warn" : ""}`}>{hint}</p>
        {recording && joinedRecording && <p className="muted small">{t("remote.alreadyRecording")}</p>}
      </div>
      </div>

      <div className="stats">
        <div className={`stat ${lowBattery ? "warn" : ""}`}>
          <span className="stat-label">{t("remote.battery")}</span>
          <span className="stat-value">
            {battery == null ? "–" : externalPower ? t("remote.externalPower") : `${battery}%`}
          </span>
          {battery != null && !externalPower && (
            <span className="meter">
              <span style={{ width: `${Math.min(100, battery)}%` }} />
            </span>
          )}
        </div>
        <div className={`stat ${lowSpace ? "warn" : ""}`}>
          <span className="stat-label">{t("remote.card")}</span>
          <span className="stat-value">
            {status?.freeBytes == null ? "–" : t("remote.cardFree", { free: bytes(status.freeBytes) })}
          </span>
          {status?.freeBytes != null && status.maxBytes ? (
            <span className="meter">
              <span style={{ width: `${100 - (100 * status.freeBytes) / status.maxBytes}%` }} />
            </span>
          ) : null}
        </div>
      </div>

      {lowBattery && <p className="warn-line">{t("remote.batteryLow")}</p>}
      {lowSpace && status?.freeBytes != null && (
        <p className="warn-line">{t("remote.cardAlmostFull", { free: bytes(status.freeBytes) })}</p>
      )}

      {toast && <div className="toast">{toast}</div>}
    </main>
  );
}
