//! Dry-run transport: only logs, writes nothing.

use super::transport::Transport;
use crate::Error;

/// Writes nothing, only logs. GET returns zeros.
#[derive(Default)]
pub struct DryRun {
    pub log: Vec<String>,
    pub echo: bool,
}

impl Transport for DryRun {
    fn get_feature(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, Error> {
        self.record(format!("GET 0x{report_id:02X} ({len} B)"));
        Ok(vec![0; len])
    }

    fn set_feature(&mut self, data: &[u8]) -> Result<(), Error> {
        let hex: Vec<String> = data.iter().map(|b| format!("{b:02X}")).collect();
        self.record(format!("SET {}", hex.join(" ")));
        Ok(())
    }
}

impl DryRun {
    fn record(&mut self, line: String) {
        if self.echo {
            println!("[dry-run] {line}");
        }
        self.log.push(line);
    }
}
