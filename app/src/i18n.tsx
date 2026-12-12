// SPDX-License-Identifier: AGPL-3.0-or-later
// English and Italian UI strings. Italian must have exactly the same keys
// (enforced by its type). Placeholders use `{name}`.

import { createContext, useContext, useMemo, useState, type ReactNode } from "react";

const en = {
  "app.tagline": "Remote control for the Wolfang GA300",

  "nav.remote": "Remote",
  "nav.settings": "Settings",
  "nav.about": "About",
  "nav.gps": "GPS",
  "nav.files": "Files",
  "files.sectionCamera": "On the camera",
  "files.sectionMerge": "Join videos",
  "merge.none": "No downloaded videos yet. Download some from the camera first.",
  "merge.format": "Format",
  "merge.name": "File name",
  "merge.up": "Move up",
  "merge.down": "Move down",
  "merge.start": "Join {n} videos",
  "merge.cancelled": "Cancelled.",
  "merge.noFfmpeg": "Joining videos needs ffmpeg on this computer (it is not available on phones). Install it from ffmpeg.org or with your package manager, then reopen the app.",
  "merge.preset.copy": "MP4, same quality (fast, no re-encoding)",
  "merge.preset.h264": "MP4 H.264 (smaller, plays everywhere)",
  "merge.preset.h264-720p": "MP4 H.264 720p (small, to share)",
  "merge.preset.h265": "MP4 H.265 (smallest, slow)",
  "merge.preset.webm": "WebM VP9 (for the web, slow)",
  "merge.help": "The videos are joined in the order shown by the numbers. They need the same size and frame rate. The result goes to the GA300Lab/merged folder inside Downloads.",
  "files.col.name": "Name",
  "files.col.type": "Type",
  "files.col.size": "Size",
  "files.col.date": "Date",
  "files.kindVideo": "Video",
  "files.kindPhoto": "Photo",
  "files.selectAll": "Select all",
  "files.selected": "{n} selected ({size})",
  "files.downloadSelected": "Download",
  "files.deleteSelected": "Delete",
  "files.queue": "File {i} of {n}",
  "files.downloaded": "downloaded",
  "files.partial": "partly downloaded",
  "files.deleted": "{n} files deleted from the card.",
  "files.deleteFailed": "{n} files could not be deleted: {first}",
  "files.confirmDelete": "Delete {n} files ({size}) from the camera's card? This cannot be undone.",
  "files.title": "Files on the camera",
  "files.recordingLocked": "Files cannot be listed or downloaded while recording.",
  "files.loading": "Reading the card…",
  "files.empty": "No photos or videos on the card.",
  "files.all": "All",
  "files.videos": "Videos",
  "files.photos": "Photos",
  "files.refresh": "Refresh",
  "files.download": "Download",
  "files.cancel": "Cancel",
  "files.savedTo": "Saved to {path}",
  "files.cancelled": "Download cancelled. Press Download to resume it.",
  "files.help": "Files are saved in the GA300Lab/files folder inside Downloads. An interrupted download resumes where it stopped.",
  "nav.live": "Live",
  "live.title": "Live view",
  "live.idle": "Press Start to see what the camera sees",
  "live.starting": "Connecting to the video…",
  "live.start": "Start",
  "live.stop": "Stop",
  "live.size": "Size",
  "live.help": "The picture is low resolution on purpose, to keep the Wi-Fi light. It does not affect what the camera records.",
  "live.unsupported": "This device cannot decode the live video (WebCodecs is missing).",
  "gps.title": "GPS track",
  "gps.help": "Records your position with this phone's GPS and saves it as GPX. It works with or without the camera.",
  "gps.recording": "Recording track",
  "gps.idle": "Not recording",
  "gps.points": "Points",
  "gps.distance": "Distance",
  "gps.accuracy": "Accuracy",
  "gps.start": "Start track",
  "gps.stop": "Stop and save",
  "gps.error": "GPS: {error}",
  "gps.keepOpen": "Keep the app open with the screen on: Android may pause the GPS of apps in the background.",
  "gps.withRec": "Start the GPS track when I start recording from the app",
  "gps.saved": "Saved {name}",
  "gps.saved.title": "Saved tracks",
  "gps.none": "No tracks yet.",
  "gps.pointsN": "{n} points",
  "gps.folder": "Folder: {folder}",

  "common.on": "On",
  "common.off": "Off",
  "common.auto": "Auto",
  "common.ok": "OK",
  "common.retry": "Retry",
  "common.language": "Language",

  "connect.title": "Connect to the camera",
  "connect.help": "Turn on the camera's Wi-Fi, connect this device to the camera's network, then tap Connect.",
  "connect.search": "Look for the camera",
  "connect.searching": "Looking…",
  "connect.found": "Found: {address}",
  "connect.notFound": "No camera answered at the usual addresses. Check that this device is on the camera's Wi-Fi.",
  "connect.notFoundScan": "No camera found on this network.",
  "connect.scan": "Search the whole network",
  "connect.address": "Camera address",
  "connect.syncClock": "Set the camera clock to this device's time",
  "connect.button": "Connect",
  "connect.connecting": "Connecting…",
  "connect.demo": "Try the demo (no camera needed)",
  "connect.failed": "Could not connect: {error}",

  "header.demo": "demo",
  "header.disconnect": "Disconnect",

  "remote.recording": "Recording",
  "remote.ready": "Ready to record",
  "remote.photoReady": "Ready for photos",
  "remote.tapToStart": "Tap to start",
  "remote.tapToStop": "Tap to stop",
  "remote.confirmStop": "Tap again to stop",
  "remote.tapToShoot": "Tap to take a photo",
  "remote.video": "Video",
  "remote.photo": "Photo",
  "remote.battery": "Battery",
  "remote.externalPower": "External power",
  "remote.card": "Card",
  "remote.cardFree": "{free} free",
  "remote.photoTaken": "Photo taken",
  "remote.alreadyRecording": "The camera was already recording when you connected: the timer starts now.",
  "remote.alertStopped": "Recording stopped. The camera is no longer recording.",
  "remote.alertLost": "Connection to the camera lost. It may still be recording, but this device cannot check.",
  "remote.hidePreview": "Hide picture",
  "remote.showPreview": "Show picture",
  "remote.reconnect": "Reconnect",
  "remote.cardAlmostFull": "Card almost full: {free} left.",
  "remote.batteryLow": "Battery low.",

  "settings.title": "Camera settings",
  "settings.loading": "Reading settings…",
  "settings.saved": "Saved",
  "settings.recordingLocked": "Settings cannot be changed while recording.",
  "settings.group.video": "Video",
  "settings.group.photo": "Photo",
  "settings.group.image": "Image",
  "settings.group.camera": "Camera",

  "setting.0xd605": "Resolution and frame rate",
  "setting.0x5003": "Photo size",
  "setting.0xd724": "Image stabilisation",
  "setting.0x5005": "White balance",
  "setting.0x500f": "ISO",
  "setting.0xd723": "Exposure compensation",
  "setting.0xd727": "Wind noise reduction",
  "setting.0xd725": "File length (loop recording)",
  "setting.0xd726": "Fast motion (hyperlapse)",
  "setting.0xd615": "Slow motion",
  "setting.0x5012": "Self-timer",
  "setting.0x5018": "Burst",
  "setting.0x501b": "Timelapse interval",
  "setting.0x501a": "Timelapse duration",
  "setting.0xd606": "Light frequency",
  "setting.0xd607": "Date stamp",
  "setting.0xd720": "Screen saver",

  "value.unlimited": "Unlimited",
  "value.minutes": "{n} min",
  "value.seconds": "{n} s",
  "value.shots": "{n} shots",
  "value.highSpeed": "High speed",
  "value.wb.1": "Auto",
  "value.wb.2": "Daylight",
  "value.wb.3": "Cloudy",
  "value.wb.4": "Fluorescent",
  "value.wb.5": "Incandescent",
  "value.date.1": "Off",
  "value.date.2": "Date",
  "value.date.3": "Date and time",

  "about.text": "GA300Lab is an independent open-source project to control the Wolfang GA300 action camera without the vendor app.",
  "about.disclaimer": "Not affiliated with, sponsored by, or endorsed by Wolfang or iCatch Technology.",
  "about.license": "License: GNU AGPL v3.0 or later",
  "about.source": "Source code: {url}",
  "about.camera": "Camera: {model}, firmware {firmware}",
  "about.clock": "Camera clock set to {clock}",
  "update.available": "GA300Lab {version} is available.",
  "update.installed": "You have {version}.",
  "update.now": "Update now",
  "update.download": "Download",
  "update.later": "Later",
  "update.downloading": "Downloading…",
  "update.progress": "Downloading {n}%…",
  "update.installing": "Installing, the app will restart…",
  "update.failed": "The update did not work: try again later or download it from GitHub.",
  "update.mobileHint": "The new version opens in the browser: install it over this one.",
  "update.updated": "Updated to GA300Lab {version}.",
  "update.whatsNew": "What's new",
  "about.version": "Version {version}",
  "about.releaseNotes": "Release notes",
  "about.updateChecks": "Check for new versions when the app starts",
};

export type Key = keyof typeof en;

const it: Record<Key, string> = {
  "app.tagline": "Telecomando per la Wolfang GA300",

  "nav.remote": "Telecomando",
  "nav.settings": "Impostazioni",
  "nav.about": "Info",
  "nav.gps": "GPS",
  "nav.files": "File",
  "files.sectionCamera": "Sulla camera",
  "files.sectionMerge": "Unisci video",
  "merge.none": "Nessun video scaricato. Scarica prima qualcosa dalla camera.",
  "merge.format": "Formato",
  "merge.name": "Nome del file",
  "merge.up": "Sposta su",
  "merge.down": "Sposta giù",
  "merge.start": "Unisci {n} video",
  "merge.cancelled": "Annullato.",
  "merge.noFfmpeg": "Per unire i video serve ffmpeg su questo computer (sui telefoni non c'è). Installalo da ffmpeg.org o con il gestore di pacchetti, poi riapri l'app.",
  "merge.preset.copy": "MP4, stessa qualità (veloce, senza ricodifica)",
  "merge.preset.h264": "MP4 H.264 (più piccolo, va ovunque)",
  "merge.preset.h264-720p": "MP4 H.264 720p (piccolo, da condividere)",
  "merge.preset.h265": "MP4 H.265 (il più piccolo, lento)",
  "merge.preset.webm": "WebM VP9 (per il web, lento)",
  "merge.help": "I video vengono uniti nell'ordine dei numeri. Devono avere la stessa dimensione e gli stessi fotogrammi al secondo. Il risultato va nella cartella GA300Lab/merged dentro Download.",
  "files.col.name": "Nome",
  "files.col.type": "Tipo",
  "files.col.size": "Dimensione",
  "files.col.date": "Data",
  "files.kindVideo": "Video",
  "files.kindPhoto": "Foto",
  "files.selectAll": "Seleziona tutto",
  "files.selected": "{n} selezionati ({size})",
  "files.downloadSelected": "Scarica",
  "files.deleteSelected": "Elimina",
  "files.queue": "File {i} di {n}",
  "files.downloaded": "scaricato",
  "files.partial": "scaricato in parte",
  "files.deleted": "{n} file eliminati dalla scheda.",
  "files.deleteFailed": "{n} file non eliminati: {first}",
  "files.confirmDelete": "Eliminare {n} file ({size}) dalla scheda della camera? L'operazione non si può annullare.",
  "files.title": "File sulla camera",
  "files.recordingLocked": "Durante la registrazione non si può leggere l'elenco né scaricare.",
  "files.loading": "Lettura della scheda…",
  "files.empty": "Nessuna foto o video sulla scheda.",
  "files.all": "Tutti",
  "files.videos": "Video",
  "files.photos": "Foto",
  "files.refresh": "Aggiorna",
  "files.download": "Scarica",
  "files.cancel": "Annulla",
  "files.savedTo": "Salvato in {path}",
  "files.cancelled": "Download annullato. Premi Scarica per riprenderlo.",
  "files.help": "I file sono salvati nella cartella GA300Lab/files dentro Download. Un download interrotto riprende da dove si era fermato.",
  "nav.live": "Live",
  "live.title": "Vista dal vivo",
  "live.idle": "Premi Avvia per vedere cosa vede la camera",
  "live.starting": "Connessione al video…",
  "live.start": "Avvia",
  "live.stop": "Ferma",
  "live.size": "Dimensione",
  "live.help": "L'immagine ha una risoluzione bassa di proposito, per non appesantire il Wi-Fi. Non cambia quello che la camera registra.",
  "live.unsupported": "Questo dispositivo non riesce a decodificare il video dal vivo (manca WebCodecs).",
  "gps.title": "Traccia GPS",
  "gps.help": "Registra la tua posizione con il GPS del telefono e la salva in GPX. Funziona con o senza la camera.",
  "gps.recording": "Traccia in registrazione",
  "gps.idle": "Non in registrazione",
  "gps.points": "Punti",
  "gps.distance": "Distanza",
  "gps.accuracy": "Precisione",
  "gps.start": "Avvia traccia",
  "gps.stop": "Ferma e salva",
  "gps.error": "GPS: {error}",
  "gps.keepOpen": "Tieni l'app aperta con lo schermo acceso: Android può sospendere il GPS delle app in background.",
  "gps.withRec": "Avvia la traccia GPS quando avvio la registrazione dall'app",
  "gps.saved": "Salvata {name}",
  "gps.saved.title": "Tracce salvate",
  "gps.none": "Ancora nessuna traccia.",
  "gps.pointsN": "{n} punti",
  "gps.folder": "Cartella: {folder}",

  "common.on": "Attivo",
  "common.off": "Disattivo",
  "common.auto": "Automatico",
  "common.ok": "OK",
  "common.retry": "Riprova",
  "common.language": "Lingua",

  "connect.title": "Collegati alla camera",
  "connect.help": "Accendi il Wi-Fi della camera, collega questo dispositivo alla sua rete, poi tocca Connetti.",
  "connect.search": "Cerca la camera",
  "connect.searching": "Ricerca…",
  "connect.found": "Trovata: {address}",
  "connect.notFound": "Nessuna camera risponde agli indirizzi più comuni. Controlla che questo dispositivo sia sul Wi-Fi della camera.",
  "connect.notFoundScan": "Nessuna camera trovata su questa rete.",
  "connect.scan": "Cerca su tutta la rete",
  "connect.address": "Indirizzo della camera",
  "connect.syncClock": "Imposta l'orologio della camera con l'ora di questo dispositivo",
  "connect.button": "Connetti",
  "connect.connecting": "Connessione…",
  "connect.demo": "Prova la demo (senza camera)",
  "connect.failed": "Connessione non riuscita: {error}",

  "header.demo": "demo",
  "header.disconnect": "Disconnetti",

  "remote.recording": "In registrazione",
  "remote.ready": "Pronta a registrare",
  "remote.photoReady": "Pronta per le foto",
  "remote.tapToStart": "Tocca per avviare",
  "remote.tapToStop": "Tocca per fermare",
  "remote.confirmStop": "Tocca di nuovo per fermare",
  "remote.tapToShoot": "Tocca per scattare",
  "remote.video": "Video",
  "remote.photo": "Foto",
  "remote.battery": "Batteria",
  "remote.externalPower": "Alimentazione esterna",
  "remote.card": "Scheda",
  "remote.cardFree": "{free} liberi",
  "remote.photoTaken": "Foto scattata",
  "remote.alreadyRecording": "La camera stava già registrando quando ti sei collegato: il timer parte da ora.",
  "remote.alertStopped": "Registrazione interrotta. La camera non sta più registrando.",
  "remote.alertLost": "Connessione con la camera persa. Potrebbe ancora registrare, ma questo dispositivo non può verificarlo.",
  "remote.hidePreview": "Nascondi immagine",
  "remote.showPreview": "Mostra immagine",
  "remote.reconnect": "Ricollegati",
  "remote.cardAlmostFull": "Scheda quasi piena: restano {free}.",
  "remote.batteryLow": "Batteria scarica.",

  "settings.title": "Impostazioni della camera",
  "settings.loading": "Lettura delle impostazioni…",
  "settings.saved": "Salvato",
  "settings.recordingLocked": "Le impostazioni non si possono cambiare durante la registrazione.",
  "settings.group.video": "Video",
  "settings.group.photo": "Foto",
  "settings.group.image": "Immagine",
  "settings.group.camera": "Camera",

  "setting.0xd605": "Risoluzione e fotogrammi",
  "setting.0x5003": "Dimensione foto",
  "setting.0xd724": "Stabilizzazione",
  "setting.0x5005": "Bilanciamento del bianco",
  "setting.0x500f": "ISO",
  "setting.0xd723": "Compensazione esposizione",
  "setting.0xd727": "Riduzione rumore del vento",
  "setting.0xd725": "Durata file (registrazione in loop)",
  "setting.0xd726": "Movimento accelerato (hyperlapse)",
  "setting.0xd615": "Rallentatore",
  "setting.0x5012": "Autoscatto",
  "setting.0x5018": "Raffica",
  "setting.0x501b": "Intervallo timelapse",
  "setting.0x501a": "Durata timelapse",
  "setting.0xd606": "Frequenza della luce",
  "setting.0xd607": "Data in sovraimpressione",
  "setting.0xd720": "Salvaschermo",

  "value.unlimited": "Illimitata",
  "value.minutes": "{n} min",
  "value.seconds": "{n} s",
  "value.shots": "{n} scatti",
  "value.highSpeed": "Alta velocità",
  "value.wb.1": "Automatico",
  "value.wb.2": "Luce diurna",
  "value.wb.3": "Nuvoloso",
  "value.wb.4": "Fluorescente",
  "value.wb.5": "Incandescenza",
  "value.date.1": "Disattivata",
  "value.date.2": "Data",
  "value.date.3": "Data e ora",

  "about.text": "GA300Lab è un progetto open source indipendente per comandare l'action camera Wolfang GA300 senza l'app del produttore.",
  "about.disclaimer": "Non affiliato, sponsorizzato o approvato da Wolfang o da iCatch Technology.",
  "about.license": "Licenza: GNU AGPL v3.0 o successiva",
  "about.source": "Codice sorgente: {url}",
  "about.camera": "Camera: {model}, firmware {firmware}",
  "about.clock": "Orologio della camera impostato a {clock}",
  "update.available": "È disponibile GA300Lab {version}.",
  "update.installed": "Hai la {version}.",
  "update.now": "Aggiorna ora",
  "update.download": "Scarica",
  "update.later": "Più tardi",
  "update.downloading": "Download in corso…",
  "update.progress": "Download {n}%…",
  "update.installing": "Installazione, l'app si riavvierà…",
  "update.failed": "L'aggiornamento non è riuscito: riprova più tardi o scaricalo da GitHub.",
  "update.mobileHint": "La nuova versione si apre nel browser: installala sopra questa.",
  "update.updated": "Aggiornato a GA300Lab {version}.",
  "update.whatsNew": "Novità",
  "about.version": "Versione {version}",
  "about.releaseNotes": "Note di rilascio",
  "about.updateChecks": "Controlla se ci sono nuove versioni all'avvio",
};

export type Lang = "en" | "it";
export const LANGS: Record<Lang, string> = { en: "English", it: "Italiano" };
const DICTS: Record<Lang, Record<Key, string>> = { en, it };

export type Params = Record<string, string | number>;
export type T = (key: Key, params?: Params) => string;

export function translate(lang: Lang, key: Key, params?: Params): string {
  let s = DICTS[lang][key] ?? en[key] ?? key;
  if (params) for (const [k, v] of Object.entries(params)) s = s.split(`{${k}}`).join(String(v));
  return s;
}

export function hasKey(key: string): key is Key {
  return key in en;
}

const STORAGE_KEY = "ga300lab.lang";

function initialLang(): Lang {
  try {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved === "en" || saved === "it") return saved;
  } catch {
    /* storage unavailable */
  }
  const nav = typeof navigator !== "undefined" ? navigator.language : "en";
  return nav.toLowerCase().startsWith("it") ? "it" : "en";
}

interface I18n {
  lang: Lang;
  setLang: (l: Lang) => void;
  t: T;
}

const Ctx = createContext<I18n | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [lang, setLangState] = useState<Lang>(initialLang);
  const value = useMemo<I18n>(
    () => ({
      lang,
      setLang: (l) => {
        setLangState(l);
        try {
          localStorage.setItem(STORAGE_KEY, l);
        } catch {
          /* storage unavailable */
        }
        document.documentElement.lang = l;
      },
      t: (key, params) => translate(lang, key, params),
    }),
    [lang],
  );
  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useI18n(): I18n {
  const v = useContext(Ctx);
  if (!v) throw new Error("useI18n outside I18nProvider");
  return v;
}

export const DICTIONARIES = DICTS;
