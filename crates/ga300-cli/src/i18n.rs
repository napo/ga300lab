// SPDX-License-Identifier: AGPL-3.0-or-later
//! User-facing strings in English and Italian.
//!
//! Language: `--lang en|it`, else `GA300_LANG`, else `LC_ALL` / `LC_MESSAGES` /
//! `LANG` (anything starting with "it" means Italian), else English.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    En,
    It,
}

impl Lang {
    pub fn parse(s: &str) -> Option<Lang> {
        let s = s.trim().to_ascii_lowercase();
        if s.starts_with("it") {
            Some(Lang::It)
        } else if s.starts_with("en") {
            Some(Lang::En)
        } else {
            None
        }
    }

    pub fn from_env() -> Lang {
        for var in ["GA300_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(v) = std::env::var(var)
                && !v.is_empty()
                && v != "C"
                && v != "POSIX"
            {
                return Lang::parse(&v).unwrap_or(Lang::En);
            }
        }
        Lang::En
    }

    pub fn t(self) -> &'static Texts {
        match self {
            Lang::En => &EN,
            Lang::It => &IT,
        }
    }
}

/// Replaces `{0}`, `{1}`, … in a template.
pub fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut s = template.to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), &a.to_string());
    }
    s
}

pub struct Texts {
    pub usage: &'static str,
    pub error: &'static str,
    pub connected: &'static str,
    pub mode: &'static str,
    pub mode_names: [(u16, &'static str); 9],
    pub capture_sent: &'static str,
    pub recording_in_progress: &'static str,
    pub listening: &'static str,
    pub objects: &'static str,
    pub folder: &'static str,
    pub downloaded: &'static str,
    pub before: &'static str,
    pub after: &'static str,
    pub clock: &'static str,
    pub read_only: &'static str,
    pub not_allowed: &'static str,
    pub firmware_guard: &'static str,
    pub destructive_guard: &'static str,
    pub missing_code: &'static str,
    pub invalid_code: &'static str,
    pub missing_value: &'static str,
    pub missing_handle: &'static str,
    pub invalid_handle: &'static str,
    pub invalid_param: &'static str,
    pub invalid_mode: &'static str,
    pub missing_host: &'static str,
    pub invalid_lang: &'static str,
    pub unknown_command: &'static str,
    pub response: &'static str,
    pub event: &'static str,
    pub info_ids: &'static str,
    pub info_ops: &'static str,
    pub info_events: &'static str,
    pub info_props: &'static str,
    pub info_formats: &'static str,
    pub ftp_files: &'static str,
    pub fetch_progress: &'static str,
    pub fetch_done: &'static str,
    pub fetch_none: &'static str,
    pub fetch_summary: &'static str,
    pub geo_missing: &'static str,
    pub geo_bad_tz: &'static str,
    pub geo_bad_number: &'static str,
    pub geo_unknown_option: &'static str,
    pub geo_track: &'static str,
    pub geo_photo: &'static str,
    pub geo_video: &'static str,
    pub geo_no_position: &'static str,
    pub geo_no_time: &'static str,
    pub geo_written: &'static str,
    pub geo_dry_run: &'static str,
    pub geo_hint: &'static str,
}

impl Texts {
    pub fn mode_name(&self, m: u16) -> &'static str {
        self.mode_names
            .iter()
            .find(|(c, _)| *c == m)
            .map(|(_, n)| *n)
            .unwrap_or("?")
    }
}

pub static EN: Texts = Texts {
    usage: "\
usage: ga300 [--host IP] [--lang en|it] [--force] <command> [args]

  info                       DeviceInfo: supported operations, events, properties
  props                      all properties with their allowed values
  get <code>                 read a property           (e.g. get 0xd605)
  set <code> <value>         write a property          (e.g. set 0xd605 \"1920x1080 30\")
  sync-time [YYYYMMDDThhmmss]  set the camera clock (default: this computer's local time)
  mode [video|photo|N]       show or change the camera mode (0xD604)
  rec-start | rec-stop       start / stop video recording
  capture                    take a photo (standard InitiateCapture)
  ls                         list files on the card
  download <handle> [file]   download a file over PTP (fine for photos; use FTP for videos)
  events [seconds]           print camera events: press buttons on camera/remote
  raw <opcode> [param...]    send any operation and show the reply
  files                      list the files on the card (FTP)
  fetch [videos|photos|NAME...] [--out DIR]
                             download files over FTP (resumes interrupted downloads)
  find [--scan]              look for the camera on the network (no camera connection needed)
  live-probe [--size WxH] [--url URL] [--play SECONDS] [--out DIR]
                             live view test: without --play it only reads the stream description
  geotag <track.gpx> <files or folders> [--out DIR] [--tz +01:00] [--shift S] [--max-gap S] [--dry-run]
                             match photos and videos to a GPX track: photos get GPS
                             in EXIF, videos a .gpx of the recording (no camera needed)

Default host: 192.168.1.1 (or the GA300_HOST environment variable).",
    error: "error",
    connected: "connected to {0}:{1} (connection #{2})",
    mode: "mode: {0} {1}",
    mode_names: [
        (1, "video (idle)"),
        (2, "shared"),
        (3, "photo"),
        (4, "idle"),
        (7, "timelapse photo (running)"),
        (8, "timelapse video (running)"),
        (9, "timelapse photo (idle)"),
        (10, "timelapse video (idle)"),
        (17, "video (RECORDING)"),
    ],
    capture_sent: "capture sent; waiting for events (ObjectAdded / CaptureComplete)...",
    recording_in_progress: "recording in progress: stop it before taking a photo",
    listening: "listening for events for {0}s: try the camera and remote buttons",
    objects: "{0} objects",
    folder: "[folder]",
    downloaded: "{0}: {1} bytes in {2}s ({3} MB/s)",
    before: "before:",
    after: "after: ",
    clock: "camera clock: {0}",
    read_only: "0x{0} is read-only",
    not_allowed: "{0} is not an allowed value (use --force to try it anyway)",
    firmware_guard: "0x{0} is the firmware file path: refusing to write it without --force",
    destructive_guard: "destructive operation (delete/format/reset): --force required",
    missing_code: "missing code (e.g. 0xd605)",
    invalid_code: "invalid code: {0}",
    missing_value: "missing value",
    missing_handle: "missing handle",
    invalid_handle: "invalid handle",
    invalid_param: "invalid parameter: {0}",
    invalid_mode: "invalid mode",
    missing_host: "missing address after --host",
    invalid_lang: "unknown language: {0} (use en or it)",
    unknown_command: "unknown command: {0}",
    response: "response 0x{0} {1}  params {2}  data {3} bytes",
    event: "event",
    info_ids: "Model/firmware: see properties 0x501e / 0x501f",
    info_ops: "Supported operations ({0}):",
    info_events: "Supported events ({0}):",
    info_props: "Supported properties ({0}):",
    info_formats: "Capture formats: {0}\nFile formats:    {1}",
    ftp_files: "{0} files on the card ({1} MB)",
    fetch_progress: "{0}  {1} / {2} MB",
    fetch_done: "{0}: done ({1} MB)",
    fetch_none: "no files match",
    fetch_summary: "{0} files in {1}",
    geo_missing: "usage: ga300 geotag <track.gpx> <files or folders...> [--out DIR] [--tz +01:00] [--shift SECONDS] [--max-gap SECONDS] [--dry-run]",
    geo_bad_tz: "invalid time zone: {0} (use e.g. +01:00)",
    geo_bad_number: "invalid number: {0}",
    geo_unknown_option: "unknown option: {0}",
    geo_track: "track: {0} points, {1} → {2} (UTC)",
    geo_photo: "{0}  {1}  →  {2}, {3}",
    geo_video: "{0}  {1}  →  {2} track points",
    geo_no_position: "{0}  {1}  →  no position (outside the track or in a gap)",
    geo_no_time: "{0}  →  {1}",
    geo_written: "{0} files written to {1} (originals unchanged)",
    geo_dry_run: "dry run: nothing written",
    geo_hint: "no matches: check the time zone (--tz) and the camera clock (--shift)",
};

pub static IT: Texts = Texts {
    usage: "\
uso: ga300 [--host IP] [--lang en|it] [--force] <comando> [argomenti]

  info                       DeviceInfo: operazioni, eventi e proprietà supportate
  props                      tutte le proprietà con i valori ammessi
  get <codice>               legge una proprietà            (es. get 0xd605)
  set <codice> <valore>      scrive una proprietà           (es. set 0xd605 \"1920x1080 30\")
  sync-time [YYYYMMDDThhmmss]  imposta l'orologio della camera (default: ora locale del PC)
  mode [video|foto|N]        mostra o cambia il modo della camera (0xD604)
  rec-start | rec-stop       avvia / ferma la registrazione video
  capture                    scatta una foto (InitiateCapture standard)
  ls                         elenca i file sulla scheda
  download <handle> [file]   scarica un file via PTP (ok per le foto; per i video usa FTP)
  events [secondi]           mostra gli eventi: premi i tasti della camera o del telecomando
  raw <opcode> [param...]    invia un'operazione qualsiasi e mostra la risposta
  files                      elenca i file sulla scheda (FTP)
  fetch [videos|photos|NOME...] [--out DIR]
                             scarica i file via FTP (riprende i download interrotti)
  find [--scan]              cerca la camera sulla rete (non serve essere connessi alla camera)
  live-probe [--size WxH] [--url URL] [--play SECONDI] [--out DIR]
                             prova del live view: senza --play legge solo la descrizione del flusso
  geotag <traccia.gpx> <file o cartelle> [--out DIR] [--tz +01:00] [--shift S] [--max-gap S] [--dry-run]
                             abbina foto e video a una traccia GPX: GPS nell'EXIF delle
                             foto, un .gpx della registrazione per i video (senza camera)

Host di default: 192.168.1.1 (o la variabile d'ambiente GA300_HOST).",
    error: "errore",
    connected: "connesso a {0}:{1} (connessione #{2})",
    mode: "modo: {0} {1}",
    mode_names: [
        (1, "video (fermo)"),
        (2, "condiviso"),
        (3, "foto"),
        (4, "inattivo"),
        (7, "timelapse foto (attivo)"),
        (8, "timelapse video (attivo)"),
        (9, "timelapse foto (fermo)"),
        (10, "timelapse video (fermo)"),
        (17, "video (IN REGISTRAZIONE)"),
    ],
    capture_sent: "scatto inviato; attendo gli eventi (ObjectAdded / CaptureComplete)...",
    recording_in_progress: "registrazione in corso: fermala prima di scattare una foto",
    listening: "ascolto gli eventi per {0}s: prova i tasti della camera e del telecomando",
    objects: "{0} oggetti",
    folder: "[cartella]",
    downloaded: "{0}: {1} byte in {2}s ({3} MB/s)",
    before: "prima:",
    after: "dopo: ",
    clock: "orologio della camera: {0}",
    read_only: "0x{0} è in sola lettura",
    not_allowed: "{0} non è tra i valori ammessi (usa --force per provarlo comunque)",
    firmware_guard: "0x{0} è il percorso del file firmware: non la scrivo senza --force",
    destructive_guard: "operazione distruttiva (delete/format/reset): serve --force",
    missing_code: "manca il codice (es. 0xd605)",
    invalid_code: "codice non valido: {0}",
    missing_value: "manca il valore",
    missing_handle: "manca l'handle",
    invalid_handle: "handle non valido",
    invalid_param: "parametro non valido: {0}",
    invalid_mode: "modo non valido",
    missing_host: "manca l'indirizzo dopo --host",
    invalid_lang: "lingua sconosciuta: {0} (usa en o it)",
    unknown_command: "comando sconosciuto: {0}",
    response: "risposta 0x{0} {1}  params {2}  dati {3} byte",
    event: "evento",
    info_ids: "Modello/firmware: vedi le proprietà 0x501e / 0x501f",
    info_ops: "Operazioni supportate ({0}):",
    info_events: "Eventi supportati ({0}):",
    info_props: "Proprietà supportate ({0}):",
    info_formats: "Formati di cattura: {0}\nFormati dei file:   {1}",
    ftp_files: "{0} file sulla scheda ({1} MB)",
    fetch_progress: "{0}  {1} / {2} MB",
    fetch_done: "{0}: completato ({1} MB)",
    fetch_none: "nessun file corrisponde",
    fetch_summary: "{0} file in {1}",
    geo_missing: "uso: ga300 geotag <traccia.gpx> <file o cartelle...> [--out DIR] [--tz +01:00] [--shift SECONDI] [--max-gap SECONDI] [--dry-run]",
    geo_bad_tz: "fuso orario non valido: {0} (usa ad es. +01:00)",
    geo_bad_number: "numero non valido: {0}",
    geo_unknown_option: "opzione sconosciuta: {0}",
    geo_track: "traccia: {0} punti, {1} → {2} (UTC)",
    geo_photo: "{0}  {1}  →  {2}, {3}",
    geo_video: "{0}  {1}  →  {2} punti della traccia",
    geo_no_position: "{0}  {1}  →  nessuna posizione (fuori dalla traccia o in un buco del segnale)",
    geo_no_time: "{0}  →  {1}",
    geo_written: "{0} file scritti in {1} (originali non modificati)",
    geo_dry_run: "prova: non ho scritto nulla",
    geo_hint: "nessun abbinamento: controlla il fuso orario (--tz) e l'orologio della camera (--shift)",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_language() {
        assert_eq!(Lang::parse("it_IT.UTF-8"), Some(Lang::It));
        assert_eq!(Lang::parse("en_US.UTF-8"), Some(Lang::En));
        assert_eq!(Lang::parse("de_DE"), None);
    }

    #[test]
    fn fills_placeholders() {
        assert_eq!(fill(EN.mode, &[&17, &"x"]), "mode: 17 x");
    }

    #[test]
    fn same_modes_in_both_languages() {
        let en: Vec<u16> = EN.mode_names.iter().map(|m| m.0).collect();
        let it: Vec<u16> = IT.mode_names.iter().map(|m| m.0).collect();
        assert_eq!(en, it);
    }
}
