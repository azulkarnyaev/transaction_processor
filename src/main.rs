mod ledger;
mod parser;

use std::{env, fs::File};

use crate::{
    ledger::Ledger,
    parser::{parse_csv_file, to_csv_string},
};
use anyhow::Result;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Missing input file name");
        std::process::exit(1);
    }
    let input_file = &args[1];
    let mut ledger: Ledger = Default::default();
    let file = File::open(input_file)?;
    let transactions = parse_csv_file(file)?;
    let transactions_len = transactions.len();
    match ledger.process_transactions(transactions.into_iter()) {
        Ok(()) => {
            println!("Successfully parsed {} transactions:", transactions_len);
        }
        Err(e) => {
            eprintln!("Error processing transactions: {}", e);
            std::process::exit(1);
        }
    }
    let accounts = ledger.get_accounts();
    let csv_string = to_csv_string(accounts)?;
    println!("{}", csv_string);
    Ok(())
}
