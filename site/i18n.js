// SPDX-License-Identifier: AGPL-3.0-or-later
// Site translations. English is also written in index.html (no-JS fallback).
window.SITE_TEXT = {
  en: {
    title: "GA300Lab — Open tools for the Wolfang GA300",
    tagline:
      "Use your phone or computer as the remote of your Wolfang GA300: start and stop recording, see if it is still recording, change every setting, and georeference photos and videos with a GPS track. Local only, no cloud.",
    download: "Download",
    downloadVersion: "Download {tag}",
    source: "Source on GitHub",
    releaseInfo: "Latest release from GitHub.",
    releaseLatest: "Latest release: {tag} ({date})",
    releaseFallback: "See all builds on the GitHub releases page.",
    versionBadge: "Version {version} · {date}",
    androidFiles: "APK",
    androidDebug: "Test APK (debug)",
    windowsFiles: "Installer (.exe / .msi)",
    macFiles: "Apple Silicon and Intel (.dmg)",
    iosFiles: "Unsigned IPA (experimental)",
    cliTitle: "ga300 command",
    cliFiles: "Linux, macOS, Windows",
    downloadNote:
      "All builds are produced by GitHub Actions from the public source code. Windows builds are not code-signed, so SmartScreen may warn on first launch; on macOS open the app the first time with right click → Open. On Android, allow installation from your browser or file manager. The installed apps tell you when a new version is out.",
    featuresTitle: "What it does",
    f1Title: "Your phone as the remote",
    f1Text:
      "Connect to the camera's Wi-Fi and start or stop recording with one big button. Stopping needs a second tap, so a stray touch cannot end the recording of a match.",
    f2Title: "Know it is still recording",
    f2Text:
      "The camera gives little feedback from a distance. The app shows the recording timer, battery and free space on the card, and raises an alarm with vibration and sound if recording stops or the connection drops.",
    f3Title: "Every setting",
    f3Text:
      "Resolution and frame rate up to 4K60, stabilisation, white balance, ISO, exposure, loop recording, slow and fast motion, timelapse, self-timer: all with readable names in English and Italian.",
    f4Title: "GPS track and geotagging",
    f4Text:
      "The GA300 has no GPS: the app records a track with your phone and saves it as GPX. The ga300 command matches it to your files: GPS coordinates in every photo, and the path followed during each video.",
    f5Title: "Your files, your way",
    f5Text:
      "Download photos and videos over Wi-Fi with the ga300 command, resuming where an interrupted download stopped. No account, no cloud service: GA300Lab talks only to the camera.",
    f6Title: "Open source",
    f6Text:
      "Built with Rust, Tauri, React and TypeScript, licensed under the GNU AGPL-3.0. The camera protocol is documented in the repository for anyone with a GA300 or another iCatch-based camera.",
    screenshotsTitle: "Screenshots",
    shotRemote: "Ready to record",
    shotRecording: "Recording, with timer",
    shotGps: "GPS track",
    shotSettings: "Camera settings",
    roadmapTitle: "Roadmap",
    r1: "<strong>Remote control</strong> — recording, photo, settings, status and alarm over Wi-Fi",
    r2: "<strong>Files and GPS</strong> — download over FTP, GPS track from the phone, geotagged photos and videos",
    r3: "<strong>In the app</strong> — live view, media browser and downloads from the phone",
    r4: "<strong>Computer vision</strong> — object detection on video frames, each object with its position on the map",
    r5: "<strong>More</strong> — GPS in the background, USB connection",
    disclaimer:
      "GA300Lab is an independent open-source project and is not affiliated with, sponsored by, or endorsed by Wolfang or iCatch Technology. All trademarks belong to their respective owners.",
    copyright: "© 2026 Maurizio Napolitano. Free software under the GNU AGPL-3.0:",
    sourceCode: "source code",
    changelog: "What's new",
    allReleases: "All releases",
  },
  it: {
    title: "GA300Lab — Strumenti open source per la Wolfang GA300",
    tagline:
      "Usa il telefono o il computer come telecomando della tua Wolfang GA300: avvia e ferma la registrazione, controlla che stia ancora registrando, cambia ogni impostazione e georeferenzia foto e video con una traccia GPS. Tutto in locale, senza cloud.",
    download: "Scarica",
    downloadVersion: "Scarica {tag}",
    source: "Codice su GitHub",
    releaseInfo: "Ultima release da GitHub.",
    releaseLatest: "Ultima release: {tag} ({date})",
    releaseFallback: "Tutte le build sono nella pagina delle release su GitHub.",
    versionBadge: "Versione {version} · {date}",
    androidFiles: "APK",
    androidDebug: "APK di prova (debug)",
    windowsFiles: "Installer (.exe / .msi)",
    macFiles: "Apple Silicon e Intel (.dmg)",
    iosFiles: "IPA non firmato (sperimentale)",
    cliTitle: "comando ga300",
    cliFiles: "Linux, macOS, Windows",
    downloadNote:
      "Tutte le build sono prodotte da GitHub Actions a partire dal codice sorgente pubblico. Le build per Windows non sono firmate, quindi SmartScreen può avvisare al primo avvio; su macOS apri l'app la prima volta con clic destro → Apri. Su Android consenti l'installazione dal browser o dal file manager. Le app installate avvisano quando esce una nuova versione.",
    featuresTitle: "Cosa fa",
    f1Title: "Il telefono come telecomando",
    f1Text:
      "Collegati al Wi-Fi della camera e avvia o ferma la registrazione con un grande tasto. Per fermare serve un secondo tocco, così un tocco per sbaglio non interrompe la ripresa di una partita.",
    f2Title: "Sai se sta ancora registrando",
    f2Text:
      "Da lontano la camera dà poche indicazioni. L'app mostra il timer di registrazione, la batteria e lo spazio sulla scheda, e fa scattare un allarme con vibrazione e suono se la registrazione si ferma o la connessione cade.",
    f3Title: "Tutte le impostazioni",
    f3Text:
      "Risoluzione e fotogrammi fino a 4K60, stabilizzazione, bilanciamento del bianco, ISO, esposizione, registrazione in loop, rallentatore e accelerato, timelapse, autoscatto: tutto con nomi leggibili in italiano e in inglese.",
    f4Title: "Traccia GPS e georeferenziazione",
    f4Text:
      "La GA300 non ha il GPS: l'app registra una traccia con il telefono e la salva in GPX. Il comando ga300 la abbina ai tuoi file: coordinate GPS in ogni foto e il percorso fatto durante ogni video.",
    f5Title: "I tuoi file, come vuoi tu",
    f5Text:
      "Scarica foto e video via Wi-Fi con il comando ga300, che riprende da dove un download si era interrotto. Nessun account, nessun servizio cloud: GA300Lab parla solo con la camera.",
    f6Title: "Open source",
    f6Text:
      "Realizzato con Rust, Tauri, React e TypeScript, con licenza GNU AGPL-3.0. Il protocollo della camera è documentato nel repository, per chiunque abbia una GA300 o un'altra camera con chip iCatch.",
    screenshotsTitle: "Schermate",
    shotRemote: "Pronta a registrare",
    shotRecording: "In registrazione, con timer",
    shotGps: "Traccia GPS",
    shotSettings: "Impostazioni della camera",
    roadmapTitle: "Roadmap",
    r1: "<strong>Telecomando</strong> — registrazione, foto, impostazioni, stato e allarme via Wi-Fi",
    r2: "<strong>File e GPS</strong> — download via FTP, traccia GPS dal telefono, foto e video georeferenziati",
    r3: "<strong>Nell'app</strong> — live view, galleria e download dal telefono",
    r4: "<strong>Computer vision</strong> — riconoscimento oggetti nei fotogrammi dei video, ognuno con la sua posizione sulla mappa",
    r5: "<strong>Altro</strong> — GPS in background, connessione USB",
    disclaimer:
      "GA300Lab è un progetto open source indipendente e non è affiliato, sponsorizzato o approvato da Wolfang o da iCatch Technology. Tutti i marchi appartengono ai rispettivi proprietari.",
    copyright: "© 2026 Maurizio Napolitano. Software libero con licenza GNU AGPL-3.0:",
    sourceCode: "codice sorgente",
    changelog: "Novità",
    allReleases: "Tutte le release",
  },
};
