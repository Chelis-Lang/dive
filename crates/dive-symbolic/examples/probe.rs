//! Prints the probe stream of the Rust engine for an exported document.
//!
//! A development tool for the differential ladder; it is not shipped. Slice
//! H3 fills it: read the document named on the command line, run the bind and
//! the search with a probe that writes JSON lines to standard output.

use std::process::ExitCode;

use dive_symbolic::Error;
use dive_symbolic::probe::AREA;

fn main() -> ExitCode {
    eprintln!("{}", Error::not_ported(AREA));
    ExitCode::from(2)
}
