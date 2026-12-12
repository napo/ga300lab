<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/ga300lab-logo-dark-bg.svg">
    <img src="brand/ga300lab-logo-light-bg.svg" alt="GA300Lab" width="420">
  </picture>
</p>

# GA300Lab

**Sito:** https://napo.github.io/ga300lab/

[![CI](https://github.com/napo/ga300lab/actions/workflows/ci.yml/badge.svg)](https://github.com/napo/ga300lab/actions/workflows/ci.yml)

[English](README.md) · **Italiano**

Toolkit open source per l'action camera **Wolfang GA300**: controllo remoto da
computer o telefono via Wi-Fi, senza l'app del produttore. In programma la
georeferenziazione con il GPS del telefono e un'app Android.

> GA300Lab è un progetto open source indipendente e non è affiliato, sponsorizzato
> o approvato da Wolfang o da iCatch Technology. Tutti i marchi appartengono ai
> rispettivi proprietari.

## Stato

Fase iniziale, solo riga di comando. Testato con una camera simulata; sono
benvenute segnalazioni di prove sulla camera vera.

| Funzione | Stato |
|---|---|
| Connessione, info camera, tutte le impostazioni | funziona |
| Avvio/stop registrazione video, stato di registrazione | funziona sulla camera vera |
| Scatto foto | funziona sulla camera vera |
| Sincronizzazione dell'orologio | implementato |
| Elenco file, download foto | implementato |
| Pagina File nell'app: tabella, selezione multipla, download (avanzamento, annulla, ripresa) ed eliminazione | funziona sulla camera vera |
| Download dei file via FTP, con ripresa | funziona sulla camera vera (login `anonymous`) |
| Ricerca della camera sulla rete (`ga300 find`, pulsante nell'app) | funziona sulla camera vera |
| Unire i video in un solo MP4 o convertirli, nell'app per computer (serve ffmpeg) | funziona con clip di prova; non su Android |
| Abbinamento GPX: GPS nelle foto, un .gpx per video | implementato |
| Vista dal vivo nell'app (RTSP, H.264), `ga300 live-probe` | funziona sulla camera vera (640x360) |
| Registrazione GPS nell'app | implementato |
| App per Android, Linux, macOS, Windows (Tauri v2) | prima versione, vedi [app/](app/README.md) |

## Compilazione

Serve [Rust](https://rustup.rs) 1.85 o successivo.

```bash
cargo build --release
./target/release/ga300 --help
```

## Uso

Collega il computer al Wi-Fi della camera, poi:

```bash
ga300 info            # cosa supporta la camera
ga300 props           # tutte le impostazioni con i valori ammessi
ga300 sync-time       # orologio della camera = ora del computer
ga300 rec-start       # avvia la registrazione
ga300 mode            # "17 video (IN REGISTRAZIONE)" mentre registra
ga300 rec-stop
ga300 set 0xd605 "1920x1080 30"   # risoluzione / fps del video
ga300 events 120      # mostra gli eventi mentre premi i tasti
```

### File e GPS

```bash
ga300 files                         # file sulla scheda
ga300 fetch videos --out ~/GA300    # download (riprende i download interrotti)
ga300 geotag traccia.gpx ~/GA300 --tz +01:00 --out ~/GA300/geo
```

`geotag` non ha bisogno della camera. Legge l'orario di ogni foto (EXIF) e di
ogni video (intestazione MP4), converte l'orologio della camera in UTC (`--tz`,
default: il fuso orario del computer; `--shift` corregge un orologio sfasato di
qualche secondo) e scrive in `--out`:

- ogni foto, copiata, con le coordinate GPS nell'EXIF;
- per ogni video, un `.gpx` con il percorso fatto durante la registrazione.

Gli originali non vengono mai modificati. `--dry-run` mostra gli abbinamenti
senza scrivere nulla. Va bene qualsiasi GPX con gli orari, per esempio quello di
un'app di tracciamento sul telefono.

L'indirizzo di default della camera è `192.168.1.1`; si cambia con `--host` o
con la variabile `GA300_HOST`.

### Lingua

I messaggi sono in inglese o in italiano. La lingua si sceglie con
`--lang en|it`, altrimenti con `GA300_LANG`, altrimenti dalla lingua del sistema
(`LANG`); il default è l'inglese.

## Struttura

| Percorso | Contenuto |
|---|---|
| `crates/icatch-ptpip` | Libreria: client PTP/IP per camere con chip iCatch. Può funzionare anche con altre camere della stessa famiglia |
| `crates/ga300-geo` | Libreria: tracce GPX, orari di scatto, georeferenziazione, posizione di qualsiasi fotogramma |
| `crates/ga300-cli` | Il comando `ga300` |
| `app/` | App multipiattaforma (Tauri v2 + React) |
| `docs/protocol.md` | Cosa si sa del protocollo della camera (in inglese) |
| `brand/` | Logo e icona (SVG/PNG); `make_logo.py` li rigenera |

## Release e aggiornamenti

Le app e il comando `ga300` si scaricano dalle
[release](https://github.com/napo/ga300lab/releases): Windows, macOS, Linux,
Android e una build sperimentale non firmata per iPhone/iPad. Le app installate
avvisano quando esce una nuova versione e si aggiornano da sole. Cosa cambia:
[CHANGELOG.md](CHANGELOG.md). Come si fanno le release (in inglese):
[docs/releases.md](docs/releases.md).

## Licenza

[GNU Affero General Public License v3.0 o successiva](LICENSE).
