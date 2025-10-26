use std::fs::File;

use anyhow::{bail, Context, Result};
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::ledger::{Account, Transaction};

#[derive(Debug, Deserialize)]
struct CsvTransaction {
    #[serde(rename = "type")]
    transaction_type: String,
    client: u16,
    tx: u32,
    amount: Option<Decimal>,
}

#[derive(Debug, Deserialize, serde::Serialize)]
pub struct CsvAccount {
    client: u16,
    available: Decimal,
    held: Decimal,
    total: Decimal,
    locked: bool,
}

impl Into<CsvAccount> for Account {
    fn into(self) -> CsvAccount {
        CsvAccount {
            client: self.client_id,
            available: self.available,
            held: self.held,
            total: self.total,
            locked: self.locked,
        }
    }
}

pub fn parse_csv_file(file_path: &str) -> Result<Vec<Transaction>> {
    let file = File::open(file_path)?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(file);
    let mut transactions = Vec::new();

    for result in reader.deserialize() {
        let csv_transaction: CsvTransaction = result?;
        let transaction = csv_to_transaction(&csv_transaction)?;
        transactions.push(transaction);
    }

    Ok(transactions)
}

pub fn to_csv_string(
    accounts: Vec<Account>,
) -> Result<String> {
    let mut wtr = csv::WriterBuilder::new()
        .from_writer(vec![]);
    
    // Convert Account to CsvAccount and serialize
    for account in accounts {
        let csv_account: CsvAccount = account.into();
        wtr.serialize(csv_account)?;
    }
    
    let data = wtr.into_inner()?;
    let csv_string = String::from_utf8(data)?;
    
    Ok(csv_string)
}

fn csv_to_transaction(csv_tx: &CsvTransaction) -> Result<Transaction> {
    match csv_tx.transaction_type.as_str() {
        "deposit" => {
            let amount = csv_tx
                .amount
                .with_context(|| "Missing amount for deposit")?;
            Ok(Transaction::Deposit {
                id: csv_tx.tx,
                client_id: csv_tx.client,
                amount,
            })
        }
        "withdrawal" => {
            let amount = csv_tx
                .amount
                .with_context(|| "Missing amount for withdrawal")?;
            Ok(Transaction::Withdrawal {
                id: csv_tx.tx,
                client_id: csv_tx.client,
                amount,
            })
        }
        "dispute" => Ok(Transaction::Dispute {
            id: csv_tx.tx,
            client_id: csv_tx.client,
        }),
        "resolve" => Ok(Transaction::Resolve {
            id: csv_tx.tx,
            client_id: csv_tx.client,
        }),
        "chargeback" => Ok(Transaction::Chargeback {
            id: csv_tx.tx,
            client_id: csv_tx.client,
        }),
        _ => bail!("Unknown transaction type: {}", csv_tx.transaction_type),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    #[test]
    fn test_to_csv_string() {
        let accounts = vec![
            Account {
                client_id: 1,
                available: Decimal::from(100),
                held: Decimal::from(50),
                total: Decimal::from(150),
                locked: false,
            },
            Account {
                client_id: 2,
                available: Decimal::from(200),
                held: Decimal::from(0),
                total: Decimal::from(200),
                locked: true,
            },
        ];

        let csv_string = to_csv_string(accounts).unwrap();
        let expected = "client,available,held,total,locked\n1,100,50,150,false\n2,200,0,200,true\n";
        
        assert_eq!(csv_string, expected);
    }
}
