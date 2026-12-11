<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/ga300lab-logo-dark-bg.svg">
    <img src="brand/ga300lab-logo-light-bg.svg" alt="GA300Lab" width="420">
  </picture>
</p>

# GA300Lab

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
| Avvio/stop registrazione video, stato di registrazione | implementato, da confermare sulla camera |
| Scatto foto | implementato, da confermare sulla camera |
| Sincronizzazione dell'orologio | implementato |
| Elenco file, download foto | implementato |
| Download video (FTP), live view (RTSP) | in programma |
| Traccia GPS del telefono → GPX / file georeferenziati | in programma |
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
| `crates/ga300-cli` | Il comando `ga300` |
| `app/` | App multipiattaforma (Tauri v2 + React) |
| `docs/protocol.md` | Cosa si sa del protocollo della camera (in inglese) |
| `brand/` | Logo e icona (SVG/PNG); `make_logo.py` li rigenera |

## Release

Il push di un tag come `v0.1.0` pubblica una release su GitHub con il comando
`ga300` per Linux (x86_64, ARM64), macOS (Apple Silicon, Intel) e Windows.

## Licenza

[GNU Affero General Public License v3.0 o successiva](LICENSE).
