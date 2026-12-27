mod inventory;
mod inventory_error;
mod stock_operation;

use std::{env, process::ExitCode};

use crate::{inventory::Inventory, stock_operation::StockOperation};

fn main() -> ExitCode {
    let mut inventory = Inventory::default();

    for argument in env::args().skip(1) {
        let Some((name, quantity)) = argument.split_once(':') else {
            eprintln!("invalid stock operation: {argument}");
            return ExitCode::FAILURE;
        };

        let Ok(quantity) = quantity.parse::<i32>() else {
            eprintln!("invalid quantity: {quantity}");
            return ExitCode::FAILURE;
        };

        let operation = if quantity >= 0 {
            StockOperation::Receive(quantity.unsigned_abs())
        } else {
            StockOperation::Dispatch(quantity.unsigned_abs())
        };

        if let Err(error) = inventory.apply(name, operation) {
            eprintln!("{error:?}");
            return ExitCode::FAILURE;
        }
    }

    for (name, quantity) in inventory.entries() {
        println!("{name}: {quantity}");
    }

    ExitCode::SUCCESS
}
