mod cli_environment;
mod entry_point;
mod storage;
mod templates;

use std::error::Error;

use crate::entry_point::EntryPoint;

fn main() -> Result<(), Box<dyn Error>> {
    EntryPoint::new().execute()
}
