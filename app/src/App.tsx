// SPDX-License-Identifier: AGPL-3.0-or-later
import { useCallback, useState } from "react";
import { useI18n } from "./i18n";
import { AboutPage } from "./pages/AboutPage";
import { ConnectPage } from "./pages/ConnectPage";
import { FilesPage } from "./pages/FilesPage";
import { GpsPage } from "./pages/GpsPage";
import { LivePage } from "./pages/LivePage";
import { RemotePage } from "./pages/RemotePage";
import { SettingsPage } from "./pages/SettingsPage";
import { useCamera } from "./useCamera";
import { useTrack } from "./useTrack";
import { UpdateNotice } from "./UpdateNotice";

const WITH_REC_KEY = "ga300lab.gpsWithRec";

function loadWithRec(): boolean {
  try {
    return localStorage.getItem(WITH_REC_KEY) === "1";
  } catch {
    return false;
  }
}

type Tab = "remote" | "live" | "files" | "gps" | "settings" | "about";

export function App() {
  const { t } = useI18n();
  const cam = useCamera();
  const { backend, status, info, alert } = cam.state;
  const [tab, setTab] = useState<Tab>("remote");
  const [reconnecting, setReconnecting] = useState(false);
  const recording = status?.recording ?? false;
  const track = useTrack();
  const [withRec, setWithRec] = useState(loadWithRec);

  const changeWithRec = (v: boolean) => {
    setWithRec(v);
    try {
      localStorage.setItem(WITH_REC_KEY, v ? "1" : "0");
    } catch {
      /* storage unavailable */
    }
  };

  const startRecording = useCallback(async () => {
    await cam.startRecording();
    if (withRec && !track.state.recording) await track.start();
  }, [cam, withRec, track]);

  const reconnect = async () => {
    setReconnecting(true);
    try {
      await cam.connect(cam.state.lastHost, false, false);
      cam.dismissAlert();
    } catch {
      /* stay on the alert; the user can retry or dismiss */
    } finally {
      setReconnecting(false);
    }
  };

  return (
    <div className={`app ${recording ? "is-recording" : ""}`}>
      <header className="topbar">
        <img src="/icon.png" alt="" className="topbar-logo" />
        <span className="topbar-title">GA300Lab</span>
        {backend?.demo && <span className="pill">{t("header.demo")}</span>}
        {recording && <span className="rec-dot" aria-label={t("remote.recording")} />}
        <span className="spacer" />
        {backend && (
          <button className="btn small ghost" onClick={cam.disconnect}>
            {t("header.disconnect")}
          </button>
        )}
      </header>
      <UpdateNotice />

      <div className="content">
        {tab === "gps" ? (
          <GpsPage
            track={track.state}
            onStart={track.start}
            onStop={track.stop}
            list={track.list}
            withRec={withRec}
            onWithRec={changeWithRec}
          />
        ) : tab === "about" ? (
          <AboutPage info={info} />
        ) : !backend ? (
          <ConnectPage initialHost={cam.state.lastHost} onConnect={cam.connect} />
        ) : tab === "files" ? (
          <FilesPage backend={backend} recording={recording} />
        ) : tab === "live" ? (
          <LivePage backend={backend} />
        ) : tab === "remote" ? (
          <RemotePage
            backend={backend}
            status={status}
            recordingSince={cam.state.recordingSince}
            joinedRecording={cam.state.joinedRecording}
            onStart={startRecording}
            onStop={cam.stopRecording}
            onRefresh={cam.refresh}
          />
        ) : (
          <SettingsPage backend={backend} recording={recording} />
        )}
      </div>

      <nav className="bottomnav">
        {(["remote", "live", "files", "gps", "settings", "about"] as Tab[]).map((k) => (
          <button key={k} className={tab === k ? "active" : ""} onClick={() => setTab(k)}>
            <NavIcon tab={k} />
            <span>{t(`nav.${k}`)}</span>
            {k === "gps" && track.state.recording && <span className="nav-badge" />}
          </button>
        ))}
      </nav>

      {alert && (
        <div className="alert-overlay" role="alertdialog">
          <div className="alert-box">
            <div className="alert-icon">!</div>
            <p>{alert === "stopped" ? t("remote.alertStopped") : t("remote.alertLost")}</p>
            <div className="alert-actions">
              {alert === "lost" && !backend && (
                <button className="btn primary" onClick={reconnect} disabled={reconnecting}>
                  {reconnecting ? t("connect.connecting") : t("remote.reconnect")}
                </button>
              )}
              <button className="btn" onClick={cam.dismissAlert}>
                {t("common.ok")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function NavIcon({ tab }: { tab: Tab }) {
  const common = { width: 22, height: 22, viewBox: "0 0 24 24", fill: "none", stroke: "currentColor", strokeWidth: 2 };
  if (tab === "remote")
    return (
      <svg {...common}>
        <circle cx="12" cy="12" r="9" />
        <circle cx="12" cy="12" r="4" fill="currentColor" />
      </svg>
    );
  if (tab === "live")
    return (
      <svg {...common} strokeLinecap="round" strokeLinejoin="round">
        <rect x="3" y="6" width="13" height="12" rx="2" />
        <path d="M16 10l5-3v10l-5-3z" />
      </svg>
    );
  if (tab === "files")
    return (
      <svg {...common} strokeLinecap="round" strokeLinejoin="round">
        <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
      </svg>
    );
  if (tab === "gps")
    return (
      <svg {...common} strokeLinecap="round" strokeLinejoin="round">
        <path d="M12 21s-7-6.2-7-11.5A7 7 0 0 1 19 9.5C19 14.8 12 21 12 21z" />
        <circle cx="12" cy="9.5" r="2.5" />
      </svg>
    );
  if (tab === "settings")
    return (
      <svg {...common} strokeLinecap="round">
        <path d="M4 7h10M18 7h2M4 17h4M12 17h8" />
        <circle cx="16" cy="7" r="2" />
        <circle cx="10" cy="17" r="2" />
      </svg>
    );
  return (
    <svg {...common} strokeLinecap="round">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v6M12 7.5v.5" />
    </svg>
  );
}
