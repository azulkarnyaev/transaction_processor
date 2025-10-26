use std::collections::{HashMap, HashSet};

use anyhow::{bail, Ok, Result};
use rust_decimal::Decimal;

#[derive(Debug, Clone)]
pub struct Account {
    pub client_id: u16,
    pub available: Decimal,
    pub held: Decimal,
    pub total: Decimal,
    pub locked: bool,
}

#[derive(Debug, PartialEq)]
pub enum Transaction {
    Deposit {
        id: u32,
        client_id: u16,
        amount: Decimal,
    },
    Withdrawal {
        id: u32,
        client_id: u16,
        amount: Decimal,
    },
    Dispute {
        id: u32,
        client_id: u16,
    },
    Resolve {
        id: u32,
        client_id: u16,
    },
    Chargeback {
        id: u32,
        client_id: u16,
    },
}

pub struct Ledger {
    accounts: HashMap<u16, Account>,
    transactions: HashMap<u32, Transaction>,
    disputes: HashSet<u32>,
}

impl Account {
    pub fn new(client_id: u16) -> Self {
        Self {
            client_id,
            available: Decimal::from(0),
            held: Decimal::from(0),
            total: Decimal::from(0),
            locked: false,
        }
    }

    pub fn deposit(&mut self, amount: Decimal) -> Result<()> {
        self.check_account_status()?;
        self.available += amount;
        self.total += amount;
        Ok(())
    }

    pub fn withdraw(&mut self, amount: Decimal) -> Result<()> {
        self.check_account_status()?;
        if amount > self.available {
            bail!("Fail to withdraw: insufficient funds. Account id: {}, Available: {}, Withdrawal: {}", self.client_id, self.available, amount);
        }
        self.available -= amount;
        self.total -= amount;
        Ok(())
    }

    pub fn dispute(&mut self, amount: Decimal) -> Result<()> {
        self.check_account_status()?;
        self.held += amount;
        self.available -= amount;
        Ok(())
    }

    pub fn resolve(&mut self, amount: Decimal) -> Result<()> {
        self.check_account_status()?;
        self.held -= amount;
        self.available += amount;
        Ok(())
    }

    pub fn chargeback(&mut self, amount: Decimal) -> Result<()> {
        self.check_account_status()?;
        self.held -= amount;
        self.total -= amount;
        self.locked = true;
        Ok(())
    }

    pub fn check_account_status(&self) -> Result<()> {
        if self.locked {
            bail!("Account {} is frozen", self.client_id);
        }
        return Ok(());
    }
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            accounts: HashMap::new(),
            transactions: HashMap::new(),
            disputes: HashSet::new(),
        }
    }
}

impl Ledger {
    pub fn get_accounts(&self) -> Vec<Account> {
        self.accounts.values().cloned().collect()
    }

    pub fn process_transactions(
        &mut self,
        transactions: impl Iterator<Item = Transaction>,
    ) -> Result<()> {
        for transaction in transactions {
            let tx_result = self.process_transaction(transaction);
            if let Err(e) = tx_result {
                eprintln!("Error processing transaction:\n{:#}", e);
            }
        }
        Ok(())
    }

    pub fn process_transaction(&mut self, transaction: Transaction) -> Result<()> {
        let id = match transaction {
            Transaction::Deposit {
                id,
                client_id,
                amount,
            } => {
                self.deposit(id, client_id, amount)?;
                id
            }
            Transaction::Withdrawal {
                id,
                client_id,
                amount,
            } => {
                self.withdraw(id, client_id, amount)?;
                id
            }
            Transaction::Dispute { id, client_id } => {
                self.dispute(id, client_id)?;
                id
            }
            Transaction::Resolve { id, client_id } => {
                self.resolve(id, client_id)?;
                id
            }
            Transaction::Chargeback { id, client_id } => {
                self.chargeback(id, client_id)?;
                id
            }
        };
        self.transactions.insert(id, transaction);
        Ok(())
    }

    fn deposit(&mut self, _id: u32, client_id: u16, amount: Decimal) -> Result<()> {
        let account = self
            .accounts
            .entry(client_id)
            .or_insert_with(|| Account::new(client_id));

        account.deposit(amount)?;

        Ok(())
    }

    fn withdraw(&mut self, _id: u32, client_id: u16, amount: Decimal) -> Result<()> {
        let account = self
            .accounts
            .entry(client_id)
            .or_insert_with(|| Account::new(client_id));

        account.withdraw(amount)?;

        Ok(())
    }

    fn dispute(&mut self, id: u32, client_id: u16) -> Result<()> {
        if self.disputes.contains(&id) {
            println!("Transaction {} is already disputed", id);
            return Ok(());
        }
        let amount = self.check_processed_transaction(client_id, id)?;
        if let Some(amount) = amount {
            let account = self.accounts.get_mut(&client_id);
            if let Some(account) = account {
                // TODO: Check the whether withdrawal makes sense
                account.dispute(amount)?;
            } else {
                bail!("Account not found for client {}", client_id);
            }
            self.disputes.insert(id);
        }
        Ok(())
    }

    fn resolve(&mut self, id: u32, client_id: u16) -> Result<()> {
        if !self.disputes.contains(&id) {
            println!("Transaction {} is not disputed", id);
            return Ok(());
        }
        let amount = self.check_processed_transaction(client_id, id)?;
        if let Some(amount) = amount {
            let account = self.accounts.get_mut(&client_id);
            if let Some(account) = account {
                account.resolve(amount)?;
            } else {
                bail!("Account not found for client {}", client_id);
            }
            self.disputes.remove(&id);
        }
        Ok(())
    }

    fn chargeback(&mut self, id: u32, client_id: u16) -> Result<()> {
        if !self.disputes.contains(&id) {
            println!("Transaction {} is not disputed", id);
            return Ok(());
        }
        let amount = self.check_processed_transaction(client_id, id)?;
        if let Some(amount) = amount {
            let account = self.accounts.get_mut(&client_id);
            if let Some(account) = account {
                account.chargeback(amount)?;
            } else {
                bail!("Account not found for client {}", client_id);
            }
            self.disputes.remove(&id);
        }
        Ok(())
    }

    fn check_processed_transaction(&self, client_id: u16, id: u32) -> Result<Option<Decimal>> {
        let transaction = self.transactions.get(&id);
        if let Some(transaction) = transaction {
            let (stored_client_id, amount) = match transaction {
                Transaction::Deposit {
                    amount, client_id, ..
                } => Ok((client_id, amount.clone())),
                _ => bail!("Only deposit transactions can be charged back"),
            }?;
            if *stored_client_id != client_id {
                bail!(
                    "Disputed transaction {} is not owned by client {}",
                    id,
                    client_id
                );
            }
            return Ok(Some(amount));
        }
        return Ok(None);
    }
}
