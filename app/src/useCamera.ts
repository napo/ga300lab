// SPDX-License-Identifier: AGPL-3.0-or-later
// Connection state, status polling and the "recording stopped" alarm.

import { useCallback, useEffect, useRef, useState } from "react";
import { errorText, getBackend, localTimeString, type Backend, type ConnectInfo, type Status } from "./api";

const POLL_MS = 2000;
/** A stop the user asked for within this window is not an alarm. */
const USER_STOP_GRACE_MS = 8000;

export type Alert = "stopped" | "lost" | null;

export interface CameraState {
  backend: Backend | null;
  info: ConnectInfo | null;
  status: Status | null;
  /** When the current recording was first seen (ms since epoch). */
  recordingSince: number | null;
  /** True if the camera was already recording when we connected. */
  joinedRecording: boolean;
  alert: Alert;
  lastHost: string;
}

export function useCamera() {
  const [state, setState] = useState<CameraState>({
    backend: null,
    info: null,
    status: null,
    recordingSince: null,
    joinedRecording: false,
    alert: null,
    lastHost: "192.168.1.1",
  });
  const userStopAt = useRef(0);
  const firstStatus = useRef(true);
  const unsubscribe = useRef<(() => void) | null>(null);
  const backendRef = useRef<Backend | null>(null);

  const alarm = useCallback((kind: Exclude<Alert, null>) => {
    setState((s) => ({ ...s, alert: kind }));
    try {
      navigator.vibrate?.([500, 200, 500, 200, 500]);
    } catch {
      /* not supported */
    }
    beep();
  }, []);

  const applyStatus = useCallback(
    (st: Status) => {
      setState((s) => {
        const was = s.status?.recording ?? false;
        let { recordingSince, joinedRecording } = s;
        if (st.recording && !was) {
          recordingSince = Date.now();
          joinedRecording = firstStatus.current;
        }
        if (!st.recording) {
          recordingSince = null;
          joinedRecording = false;
        }
        const unexpected = was && !st.recording && Date.now() - userStopAt.current > USER_STOP_GRACE_MS;
        if (unexpected) queueMicrotask(() => alarm("stopped"));
        firstStatus.current = false;
        return { ...s, status: st, recordingSince, joinedRecording };
      });
    },
    [alarm],
  );

  const connect = useCallback(
    async (host: string, syncClock: boolean, demo: boolean) => {
      const backend = getBackend(demo);
      const info = await backend.connect(host, syncClock ? localTimeString() : null);
      backendRef.current = backend;
      firstStatus.current = true;
      unsubscribe.current?.();
      unsubscribe.current = await backend.subscribe(
        () => {
          // Any camera event may mean a state change: refresh right away.
          backend.status().then(applyStatus, () => {});
        },
        () => {
          setState((s) => {
            if (s.status?.recording) queueMicrotask(() => alarm("lost"));
            return { ...s, backend: null };
          });
        },
      );
      setState((s) => ({ ...s, backend, info, status: null, alert: null, lastHost: host }));
      applyStatus(await backend.status());
    },
    [alarm, applyStatus],
  );

  const disconnect = useCallback(async () => {
    unsubscribe.current?.();
    unsubscribe.current = null;
    const b = backendRef.current;
    backendRef.current = null;
    setState((s) => ({ ...s, backend: null, info: null, status: null, recordingSince: null, alert: null }));
    await b?.disconnect().catch(() => {});
  }, []);

  const refresh = useCallback(async () => {
    const b = backendRef.current;
    if (!b) return;
    try {
      applyStatus(await b.status());
    } catch (e) {
      const msg = errorText(e);
      if (/connection lost|not connected/i.test(msg)) {
        setState((s) => {
          if (s.status?.recording) queueMicrotask(() => alarm("lost"));
          return { ...s, backend: null };
        });
        backendRef.current = null;
      }
    }
  }, [alarm, applyStatus]);

  useEffect(() => {
    if (!state.backend) return;
    const id = setInterval(refresh, POLL_MS);
    return () => clearInterval(id);
  }, [state.backend, refresh]);

  const startRecording = useCallback(async () => {
    const b = backendRef.current;
    if (!b) return;
    await b.recStart();
    await refresh();
  }, [refresh]);

  const stopRecording = useCallback(async () => {
    const b = backendRef.current;
    if (!b) return;
    userStopAt.current = Date.now();
    await b.recStop();
    await refresh();
  }, [refresh]);

  const dismissAlert = useCallback(() => setState((s) => ({ ...s, alert: null })), []);

  return { state, connect, disconnect, refresh, startRecording, stopRecording, dismissAlert };
}

/** Short alarm tone; silent if audio is not available. */
function beep() {
  try {
    const Ctx = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new Ctx();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.type = "square";
    osc.frequency.value = 880;
    gain.gain.value = 0.15;
    osc.connect(gain).connect(ctx.destination);
    const now = ctx.currentTime;
    for (let i = 0; i < 3; i++) {
      gain.gain.setValueAtTime(0.15, now + i * 0.35);
      gain.gain.setValueAtTime(0, now + i * 0.35 + 0.2);
    }
    osc.start(now);
    osc.stop(now + 1.1);
    osc.onended = () => ctx.close();
  } catch {
    /* no audio */
  }
}
