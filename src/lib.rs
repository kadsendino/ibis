mod commands;
mod daemon;
mod ipc;
mod telegram;
mod utils;

use clap::{Parser, Subcommand};
use std::process::exit;

pub const DEFAULT_PORT: &str = "/dev/ttyUSB0";
pub const DEFAULT_CLOCK_FORMAT: &str = "%a %d.%m. %H:%M";

#[derive(Parser)]
#[command(version, about = "Drive an IBIS passenger display: clock, text and now playing")]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the background service (default when no command is given)
    Daemon {
        /// Serial port of the IBIS converter
        #[arg(short, long, default_value = DEFAULT_PORT)]
        port: String,
        /// Set DTR/RTS lines (try false if nothing is sent)
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        dtr: bool,
        /// Default clock format (strftime, %a = short weekday)
        #[arg(long, default_value = DEFAULT_CLOCK_FORMAT)]
        clock_format: String,
        /// Weekday names Monday..Sunday, comma separated
        #[arg(long, default_value = "Mo,Di,Mi,Do,Fr,Sa,So")]
        weekdays: String,
    },
    /// Show date and time (optionally with your own format, e.g. "%H:%M")
    Clock { format: Option<String> },
    /// Show a text (resent every minute)
    Text { text: String },
    /// Show artist and title from playerctl, alternating (max 20 characters)
    Music,
    /// Play the fake loading bar once, then return to the current mode
    Bar { title: Option<String> },
    /// Send a raw IBIS telegram (without CR and check byte), resent every minute
    Raw { telegram: String },
    /// Blank the display
    Off,
    /// Show what the daemon is doing
    Status,
    /// Stop the daemon
    Quit,
}

pub fn ibis(cli: Cli) {
    let command = cli.command.unwrap_or(Cmd::Daemon {
        port: DEFAULT_PORT.into(),
        dtr: true,
        clock_format: DEFAULT_CLOCK_FORMAT.into(),
        weekdays: "Mo,Di,Mi,Do,Fr,Sa,So".into(),
    });

    let (name, arg): (&str, Option<String>) = match command {
        Cmd::Daemon { port, dtr, clock_format, weekdays } => {
            let days: Vec<String> = weekdays.split(',').map(|d| d.trim().to_string()).collect();
            let weekdays: [String; 7] = match days.try_into() {
                Ok(d) => d,
                Err(_) => {
                    eprintln!("ibis: --weekdays needs exactly 7 names");
                    exit(1);
                }
            };
            let config = daemon::Config { port, dtr, clock_format, weekdays };
            if let Err(e) = daemon::run(config) {
                eprintln!("ibis: {e}");
                exit(1);
            }
            return;
        }
        Cmd::Clock { format } => ("clock", format),
        Cmd::Text { text } => ("text", Some(text)),
        Cmd::Music => ("music", None),
        Cmd::Bar { title } => ("bar", title),
        Cmd::Raw { telegram } => ("raw", Some(telegram)),
        Cmd::Off => ("off", None),
        Cmd::Status => ("status", None),
        Cmd::Quit => ("quit", None),
    };

    match ipc::request(name, arg.as_deref()) {
        Ok(answer) => println!("{answer}"),
        Err(e) => {
            eprintln!(
                "ibis: daemon not reachable at {} ({e})\nStart it with: ibis daemon",
                ipc::socket_path().display()
            );
            exit(1);
        }
    }
}
