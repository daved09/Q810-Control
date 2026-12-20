#![forbid(unsafe_code)]
//! quantumctl – unofficial control for the JBL Quantum 810 Wireless on Linux.
//!
//! Device commands talk directly to /dev/hidrawN (no daemon needed).
//! Sound commands (`eq`, `audio`) go to the `quantumd` daemon, which manages the PipeWire filters.
//!
//! Structure:
//! - [`cli`] – command-line definition (clap)
//! - [`device`] – commands directly on the headset (hidraw)
//! - [`monitor`] – live events from the headset
//! - [`daemon`] – connection to `quantumd`, raw requests (`ipc`)
//! - [`eq`], [`audio`] – sound commands via the daemon
//! - [`util`] – parsers and formatting

mod audio;
mod cli;
mod daemon;
mod device;
mod eq;
mod monitor;
mod util;

use std::process::ExitCode;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use quantum_core::{DryRun, Headset, HidRaw};

use cli::{Cli, Cmd};

fn main() -> ExitCode {
    // Exit quietly on `quantumctl … | head`: Rust ignores SIGPIPE, so println! panics on EPIPE.
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if info.payload_as_str().is_some_and(|m| m.contains("Broken pipe")) {
            std::process::exit(141); // 128 + SIGPIPE, like the default handler
        }
        default_hook(info);
    }));
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    match &cli.cmd {
        Cmd::List => return device::cmd_list(cli.json),
        Cmd::Eq(c) => return eq::cmd_eq(c, cli.json),
        Cmd::Audio(c) => return audio::cmd_audio(c, cli.json),
        Cmd::Ipc {
            request,
            wait,
            since,
        } => return daemon::cmd_ipc(request.as_deref(), *wait, since.as_deref()),
        _ => {}
    }
    if cli.dry_run {
        let mut h = Headset::new(DryRun { echo: true });
        h.light_interval = Duration::ZERO;
        device::device_cmd(&mut h, &cli)
    } else {
        let dev = match &cli.device {
            Some(p) => HidRaw::open(p)?,
            None => HidRaw::open_first()?,
        };
        let mut h = Headset::new(dev);
        if let Cmd::Monitor = cli.cmd {
            return monitor::cmd_monitor(h.transport_mut(), cli.json);
        }
        device::device_cmd(&mut h, &cli)
    }
}
