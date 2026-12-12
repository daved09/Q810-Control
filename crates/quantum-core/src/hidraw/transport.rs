//! Transport abstraction for feature reports.

use crate::Error;

/// Abstraction for tests and dry runs.
pub trait Transport {
    /// Reads a feature report and returns only the value bytes (without report ID).
    fn get_feature(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, Error>;
    /// Sends a feature report; `data[0]` is the report ID.
    fn set_feature(&mut self, data: &[u8]) -> Result<(), Error>;
}

impl<T: Transport + ?Sized> Transport for &mut T {
    fn get_feature(&mut self, report_id: u8, len: usize) -> Result<Vec<u8>, Error> {
        (**self).get_feature(report_id, len)
    }
    fn set_feature(&mut self, data: &[u8]) -> Result<(), Error> {
        (**self).set_feature(data)
    }
}
