use std::{env, process::ExitCode};

use order_application::OrderRepository;
use order_domain::OrderLine;

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();

    if arguments.len() != 4 {
        eprintln!("Usage: order-cli <order> <product> <quantity> <price-cents>");

        return ExitCode::FAILURE;
    }

    let Ok(quantity) = arguments[2].parse::<u32>() else {
        return ExitCode::FAILURE;
    };

    let Ok(price) = arguments[3].parse::<u32>() else {
        return ExitCode::FAILURE;
    };

    let mut repository = OrderRepository::default();

    let result = repository
        .create(arguments[0].clone())
        .and_then(|()| {
            repository.add_line(
                &arguments[0],
                OrderLine {
                    product_id: arguments[1].clone(),
                    quantity,
                    unit_price_cents: price,
                },
            )
        })
        .and_then(|()| repository.confirm(&arguments[0]));

    if let Err(error) = result {
        eprintln!("{error:?}");

        return ExitCode::FAILURE;
    }

    if let Some(order) = repository.find(&arguments[0]) {
        match order.total_cents() {
            Ok(total) => println!("{}: {total} cents", order.id),
            Err(error) => {
                eprintln!("{error:?}");

                return ExitCode::FAILURE;
            }
        }
    }

    ExitCode::SUCCESS
}
