//! The background service: owns the serial port and keeps the display updated.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Local;
use serialport::{DataBits, Parity, SerialPort, StopBits};

use crate::commands::{get_artist, get_title, is_playing};
use crate::ipc;
use crate::telegram;
use crate::utils::{clock_text, fit};

/// Resend the current content at least this often (the display may have been power-cycled).
const REFRESH: Duration = Duration::from_secs(60);
/// How long artist and title are each shown in music mode.
const MUSIC_SWAP: Duration = Duration::from_secs(5);
/// How often playerctl is asked for the current track.
const MUSIC_POLL: Duration = Duration::from_secs(2);
/// Maximum characters for artist/title in music mode.
const MUSIC_MAX: usize = 30;
const TICK: Duration = Duration::from_millis(200);
const RECONNECT: Duration = Duration::from_secs(5);

pub struct Config {
    pub port: String,
    pub dtr: bool,
    pub clock_format: String,
    pub weekdays: [String; 7],
}

#[derive(Clone, Debug)]
enum Mode {
    Clock(String),
    Text(String),
    Music,
    Raw(String),
    Off,
}

impl Mode {
    fn describe(&self) -> String {
        match self {
            Mode::Clock(f) => format!("clock ({f})"),
            Mode::Text(t) => format!("text: {t}"),
            Mode::Music => "music (playerctl)".into(),
            Mode::Raw(r) => format!("raw: {r}"),
            Mode::Off => "off".into(),
        }
    }
}

struct Animation {
    frames: Vec<(String, Duration)>,
    index: usize,
    next_at: Instant,
}

struct State {
    mode: Mode,
    animation: Option<Animation>,
    force: bool,
    quit: bool,
    connected: bool,
    last_shown: String,
}

pub fn run(cfg: Config) -> Result<(), Box<dyn std::error::Error>> {
    let path = ipc::socket_path();
    if UnixStream::connect(&path).is_ok() {
        return Err(format!("ibis daemon is already running ({})", path.display()).into());
    }
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    eprintln!("ibis: listening on {}", path.display());

    let state = Arc::new(Mutex::new(State {
        mode: Mode::Clock(cfg.clock_format.clone()),
        animation: None,
        force: true,
        quit: false,
        connected: false,
        last_shown: String::new(),
    }));

    {
        let state = Arc::clone(&state);
        let default_clock = cfg.clock_format.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                handle_client(stream, &state, &default_clock);
            }
        });
    }

    let result = main_loop(&cfg, &state);
    let _ = std::fs::remove_file(&path);
    result
}

fn handle_client(mut stream: UnixStream, state: &Arc<Mutex<State>>, default_clock: &str) {
    let mut line = String::new();
    if BufReader::new(&stream).read_line(&mut line).is_err() {
        return;
    }
    let (cmd, arg) = ipc::parse(&line);
    let mut s = state.lock().unwrap();
    let answer = match cmd.as_str() {
        "clock" => {
            s.mode = Mode::Clock(arg.unwrap_or_else(|| default_clock.to_string()));
            s.animation = None;
            format!("mode: {}", s.mode.describe())
        }
        "text" => match arg {
            Some(t) => {
                s.mode = Mode::Text(t);
                s.animation = None;
                format!("mode: {}", s.mode.describe())
            }
            None => "error: text needs an argument".into(),
        },
        "music" => {
            s.mode = Mode::Music;
            s.animation = None;
            "mode: music (playerctl)".into()
        }
        "raw" => match arg {
            Some(r) => {
                s.mode = Mode::Raw(r);
                s.animation = None;
                format!("mode: {}", s.mode.describe())
            }
            None => "error: raw needs an argument".into(),
        },
        "off" => {
            s.mode = Mode::Off;
            s.animation = None;
            "mode: off".into()
        }
        "bar" => {
            s.animation = Some(Animation {
                frames: progress_bar_frames(arg.as_deref().unwrap_or("Loading"), 10),
                index: 0,
                next_at: Instant::now(),
            });
            format!("playing progress bar, then back to {}", s.mode.describe())
        }
        "status" => format!(
            "mode: {}\nconverter: {}\nshowing: {}",
            s.mode.describe(),
            if s.connected { "connected" } else { "not connected" },
            s.last_shown
        ),
        "quit" => {
            s.quit = true;
            "daemon stopping".into()
        }
        other => format!("error: unknown command '{other}'"),
    };
    if cmd != "status" && cmd != "quit" {
        s.force = true;
    }
    drop(s);
    let _ = stream.write_all(answer.as_bytes());
}

fn open_port(cfg: &Config) -> serialport::Result<Box<dyn SerialPort>> {
    let mut p = serialport::new(&cfg.port, 1200)
        .data_bits(DataBits::Seven)
        .parity(Parity::Even)
        .stop_bits(StopBits::Two)
        .timeout(Duration::from_millis(200))
        .open()?;
    // Not every port supports DTR/RTS; ignore if unsupported.
    let _ = p.write_data_terminal_ready(cfg.dtr);
    let _ = p.write_request_to_send(cfg.dtr);
    thread::sleep(Duration::from_millis(200));
    Ok(p)
}

fn main_loop(cfg: &Config, state: &Arc<Mutex<State>>) -> Result<(), Box<dyn std::error::Error>> {
    let mut port: Option<Box<dyn SerialPort>> = None;
    let mut last_attempt: Option<Instant> = None;
    let mut last_error: Option<String> = None;
    let mut last_telegram = String::new();
    let mut last_sent = Instant::now();
    let mut music = MusicState::default();

    loop {
        thread::sleep(TICK);

        if state.lock().unwrap().quit {
            eprintln!("ibis: stopping");
            return Ok(());
        }

        // (Re)connect to the converter, e.g. after unplugging.
        if port.is_none() && last_attempt.is_none_or(|t| t.elapsed() >= RECONNECT) {
            last_attempt = Some(Instant::now());
            match open_port(cfg) {
                Ok(p) => {
                    eprintln!("ibis: connected to {}", cfg.port);
                    last_error = None;
                    port = Some(p);
                    let mut s = state.lock().unwrap();
                    s.connected = true;
                    s.force = true;
                }
                Err(e) => {
                    state.lock().unwrap().connected = false;
                    // Log each distinct problem once, not every retry.
                    let msg = e.to_string();
                    if last_error.as_deref() != Some(msg.as_str()) {
                        eprintln!("ibis: cannot open {}: {msg} (retrying every 5 s)", cfg.port);
                        last_error = Some(msg);
                    }
                }
            }
        }

        // Decide what should be on the display right now.
        let (telegram_text, shown, force) = {
            let mut s = state.lock().unwrap();

            let animation_running = match s.animation.as_ref() {
                Some(anim) if Instant::now() < anim.next_at => continue,
                // Last frame has had its time: back to the regular mode.
                Some(anim) if anim.index >= anim.frames.len() => {
                    s.animation = None;
                    s.force = true;
                    false
                }
                Some(_) => true,
                None => false,
            };

            if animation_running {
                let anim = s.animation.as_mut().unwrap();
                let (text, dur) = anim.frames[anim.index].clone();
                anim.index += 1;
                anim.next_at = Instant::now() + dur;
                (telegram::inner_text(&text), text, true)
            } else {
                let shown = match &s.mode {
                    Mode::Clock(f) => clock_text(f, &cfg.weekdays),
                    Mode::Text(t) => t.clone(),
                    Mode::Music => music
                        .display()
                        .unwrap_or_else(|| clock_text(&cfg.clock_format, &cfg.weekdays)),
                    Mode::Raw(r) => r.clone(),
                    Mode::Off => String::new(),
                };
                let (telegram_text, shown) = match &s.mode {
                    Mode::Raw(r) => (r.clone(), shown),
                    // `ibis status` reports exactly what the display can show
                    _ => (telegram::inner_text(&shown), telegram::sanitize(&shown)),
                };
                let force = std::mem::take(&mut s.force);
                (telegram_text, shown, force)
            }
        };

        let due = force || telegram_text != last_telegram || last_sent.elapsed() >= REFRESH;
        if !due {
            continue;
        }

        if let Some(p) = port.as_mut() {
            let raw = telegram::frame(&telegram_text);
            match p.write_all(&raw).and_then(|_| p.flush()) {
                Ok(()) => {
                    last_telegram = telegram_text;
                    last_sent = Instant::now();
                    state.lock().unwrap().last_shown = shown;
                }
                Err(e) => {
                    eprintln!("ibis: write failed: {e} (reconnecting)");
                    port = None;
                    state.lock().unwrap().connected = false;
                    last_telegram.clear();
                }
            }
        }
    }
}

// ---------- music (playerctl) ----------

#[derive(Default)]
struct MusicState {
    track: Option<(String, String)>,
    last_poll: Option<Instant>,
    swap_at: Option<Instant>,
    show_title: bool,
}

impl MusicState {
    /// Text for the display, or None when nothing is playing.
    fn display(&mut self) -> Option<String> {
        if self.last_poll.is_none_or(|t| t.elapsed() >= MUSIC_POLL) {
            self.last_poll = Some(Instant::now());
            let new = now_playing();
            if new != self.track {
                self.track = new;
                self.show_title = false; // start with the artist on a new track
                self.swap_at = Some(Instant::now() + MUSIC_SWAP);
            }
        }
        let (artist, title) = self.track.clone()?;

        if self.swap_at.is_none_or(|t| Instant::now() >= t) {
            self.show_title = !self.show_title;
            self.swap_at = Some(Instant::now() + MUSIC_SWAP);
        }

        let text = match (artist.is_empty(), title.is_empty()) {
            (true, _) => title,
            (_, true) => artist,
            _ if self.show_title => title,
            _ => artist,
        };
        Some(fit(&telegram::sanitize(&text), MUSIC_MAX))
    }
}

fn now_playing() -> Option<(String, String)> {
    if !is_playing() {
        return None;
    }
    let (artist, title) = (get_artist(), get_title());
    if artist.is_empty() && title.is_empty() {
        return None;
    }
    Some((artist, title))
}

// ---------- animations ----------

/// Fake loading bar: "=====----- 50%", hangs at 99 %, then "Done!".
/// Avoids [ ] { } | \ ~ because those are umlauts in the IBIS charset.
fn progress_bar_frames(title: &str, width: usize) -> Vec<(String, Duration)> {
    let step = Duration::from_millis(800);
    let mut seed = Local::now().timestamp_subsec_nanos() as u64 | 1;
    let mut random = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let bar = |percent: usize| {
        let full = width * percent / 100;
        format!("{}{} {}%", "=".repeat(full), "-".repeat(width - full), percent)
    };

    let mut frames = vec![(title.to_string(), step * 2)];
    let mut percent = 0;
    while percent < 99 {
        percent = (percent + [3, 5, 8, 10, 12][random(5) as usize]).min(99);
        let pause = if random(100) < 15 { step * 3 } else { step };
        frames.push((bar(percent), pause));
    }
    frames.push((bar(99), step * 5));
    frames.push((bar(100), step * 2));
    frames.push(("Done!".to_string(), step * 3));
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_ends_with_done_and_has_no_umlaut_chars() {
        let frames = progress_bar_frames("Loading", 10);
        assert_eq!(frames.last().unwrap().0, "Done!");
        assert!(frames.iter().any(|(t, _)| t == "=========- 99%"));
        for (t, _) in &frames {
            assert!(!t.contains(['[', ']', '{', '}', '|', '\\', '~']), "{t}");
        }
    }
}
