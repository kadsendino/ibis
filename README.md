# ibis

## Description

Drive an IBIS passenger display (VDV 300) from Linux through a USB converter.
`ibis` runs as a small background service that keeps the display updated, and you change what it shows with short commands.
By default it shows the clock.

Tested with a Gorba inner display (device address 11) on the converter from ibis-wandler.de.

## Dependencies
```
playerctl systemd-libs
```

Your user needs access to the serial port:

```
sudo usermod -aG uucp $USER     # Arch (Ubuntu/Debian: dialout)
```

Log out and in again afterwards.

## Installation

### Arch Linux

```
pacman -U ibis-1.0.0-x86_64.pkg.tar.zst
```

### Tar.gz

```
tar -xzf ibis-1.0.0-x86_64.tar.gz
./ibis
```

### Build From Source

```
git clone <this repository> ibis
cd ibis
cargo build --release
sudo install -Dm755 target/release/ibis /usr/local/bin/ibis
```

## Autostart (niri)

Add to `~/.config/niri/config.kdl`:

```kdl
spawn-at-startup "ibis" "daemon"
```

With a different port: `spawn-at-startup "ibis" "daemon" "--port" "/dev/ttyUSB1"`.

If the converter is not plugged in yet, the service keeps retrying every 5 seconds and connects as soon as it appears.

## Commands

| Command                  | Action                                                        |
|--------------------------|---------------------------------------------------------------|
| `ibis daemon`            | Run the background service (also the default with no command)|
| `ibis clock`             | Show date and time (`Mi 23.12. 20:31`)                        |
| `ibis clock "%H:%M"`     | Clock with your own format                                    |
| `ibis text "Hello"`      | Show a text, resent every minute                              |
| `ibis music`             | Artist and title from playerctl, alternating every 5 s        |
| `ibis bar`               | Fake loading bar once, then back to the current mode          |
| `ibis bar "Update 1/3"`  | Loading bar with your own title                               |
| `ibis raw "zI1Test"`     | Send a raw telegram (without CR and check byte)               |
| `ibis off`               | Blank the display                                             |
| `ibis status`            | Show mode, converter connection and the current content       |
| `ibis quit`              | Stop the service                                              |

### Daemon options

| Option                 | Default             | Description                                   |
|------------------------|---------------------|-----------------------------------------------|
| `-p, --port`           | `/dev/ttyUSB0`      | Serial port of the converter                  |
| `--dtr`                | `true`              | Set DTR/RTS (try `false` if nothing is sent)  |
| `--clock-format`       | `%a %d.%m. %H:%M`   | Default clock format, `%a` = weekday name     |
| `--weekdays`           | `Mo,Di,Mi,Do,Fr,Sa,So` | Weekday names Monday to Sunday             |

### Notes

- Music mode shows at most 30 characters, cut at a word boundary where possible. When nothing is playing it shows the clock.
- Only characters the display can show are sent. It uses the German 7-bit charset, so ä ö ü Ä Ö Ü ß § work, while `[ ] { } | \ ~ @` are replaced by look-alikes (`( ) ( ) / / - at`). Accents are simplified (é → e), typographic dashes and quotes become plain ones, and anything else (emoji, other scripts) is dropped. `ibis status` shows exactly what is on the display.
- Text is sent as telegram `zI` (DS003c, inner display text).
- The command socket lives at `$XDG_RUNTIME_DIR/ibis.sock`.

## License

The written source code is licensed under MIT License, see [LICENSE](LICENSE).
