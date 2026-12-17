use anyhow::{Context, Result};
use chrono::naive::NaiveDate;
use console::{Term, style};
use diesel::prelude::*;

use crate::cli::TransactionsArgs;
use crate::models::{Account, Split, Transaction};
use crate::utils::{format_sqlite_date, to_date};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveMode {
    SelectedSplits,
    OppositeSplit,
}

pub struct TransactionQuery {
    pub limit: i64,
    pub txid_filter: Option<String>,
    pub account_guids: Vec<String>,
    pub description_filter: Option<String>,
    pub memo_filter: Option<String>,
    pub before_filter: Option<NaiveDate>,
    pub after_filter: Option<NaiveDate>,
}

impl TransactionQuery {
    pub fn with_account_ids(self, account_ids: Vec<String>) -> Self {
        TransactionQuery {
            limit: self.limit,
            txid_filter: self.txid_filter,
            account_guids: account_ids,
            description_filter: self.description_filter,
            memo_filter: self.memo_filter,
            before_filter: self.before_filter,
            after_filter: self.after_filter,
        }
    }

    pub fn execute(&self, connection: &mut SqliteConnection) -> Result<Vec<(Split, Transaction)>> {
        use crate::schema::splits::dsl::{account_guid, memo, splits, tx_guid};
        use crate::schema::transactions::dsl::{description, post_date, transactions};

        let join = splits.inner_join(transactions);

        let mut query = join.into_boxed();
        if let Some(ref txid_txt) = self.txid_filter {
            query = query.filter(tx_guid.like(format!("%{txid_txt}%")));
        }
        if !self.account_guids.is_empty() {
            query = query.filter(account_guid.eq_any(&self.account_guids));
        }
        if let Some(ref name_txt) = self.memo_filter {
            query = query.filter(memo.like(format!("%{name_txt}%")));
        }
        if let Some(ref description_txt) = self.description_filter {
            query = query.filter(description.like(format!("%{description_txt}%")));
        }
        if let Some(after_date) = self.after_filter {
            let after_as_txt =
                format_sqlite_date(&after_date.and_hms_opt(0, 0, 0).ok_or_else(|| {
                    anyhow::anyhow!("Failed to construct time for after date {after_date}")
                })?);
            query = query.filter(post_date.ge(after_as_txt));
        }
        if let Some(before_date) = self.before_filter {
            let before_as_txt =
                format_sqlite_date(&before_date.and_hms_opt(23, 59, 59).ok_or_else(|| {
                    anyhow::anyhow!("Failed to construct time for before date {before_date}")
                })?);
            query = query.filter(post_date.le(before_as_txt));
        }

        query
            .limit(self.limit)
            .load::<(Split, Transaction)>(connection)
            .context("Error loading splits")
    }

    pub fn execute_and_process(
        &self,
        connection: &mut SqliteConnection,
        target_account: Option<&Account>,
        move_mode: Option<MoveMode>,
        term: &Term,
    ) -> Result<usize> {
        let results = self.execute(connection)?;
        match (target_account, move_mode) {
            (None, _) => Ok(Self::display(results)),
            (Some(account), Some(mode)) => {
                Self::move_splits(connection, results, account, mode, term)
            }
            (Some(_), None) => {
                anyhow::bail!("Move mode is required when a target account is specified")
            }
        }
    }

    fn display(transactions: Vec<(Split, Transaction)>) -> usize {
        let len = transactions.len();
        println!("Displaying {len} splits");
        for (split, tx) in transactions {
            println!(
                "[{}]<{}> - {} - {}",
                split.account_guid, split.tx_guid, tx, split
            );
        }
        len
    }

    fn move_splits(
        connection: &mut SqliteConnection,
        transactions: Vec<(Split, Transaction)>,
        target_account: &Account,
        mode: MoveMode,
        term: &Term,
    ) -> Result<usize> {
        use crate::schema::splits::dsl::{account_guid, splits};

        let action = match mode {
            MoveMode::SelectedSplits => "Moving",
            MoveMode::OppositeSplit => "Moving opposite split for",
        };
        let len = transactions.len();
        term.write_line(&format!(
            "{} {} splits to {}",
            action,
            style(len).cyan(),
            style(target_account).blue()
        ))?;

        for (split, tx) in transactions {
            let split_to_move = match mode {
                MoveMode::SelectedSplits => split,
                MoveMode::OppositeSplit => {
                    let other_splits: Vec<Split> = splits
                        .filter(crate::schema::splits::dsl::tx_guid.eq(&tx.guid))
                        .filter(crate::schema::splits::dsl::guid.ne(&split.guid))
                        .load::<Split>(connection)
                        .with_context(|| {
                            format!("Error loading other splits for transaction {}", tx.guid)
                        })?;

                    if other_splits.len() != 1 {
                        anyhow::bail!(
                            "Transaction {} has {} other splits; --move-opposite-split requires exactly one opposite split",
                            tx.guid,
                            other_splits.len()
                        );
                    }
                    // Safety: checked length above.
                    other_splits.into_iter().next().expect("one split")
                }
            };

            println!(
                "[{}]<{}> - {} - {}",
                split_to_move.account_guid, split_to_move.tx_guid, tx, split_to_move
            );
            let affected = diesel::update(splits.find(&split_to_move.guid))
                .set(account_guid.eq(&target_account.guid))
                .execute(connection)
                .context("Error moving split")?;
            if affected != 1 {
                anyhow::bail!(
                    "Moving split {} affected {affected} rows, expected 1",
                    split_to_move.guid
                );
            }
        }
        Ok(len)
    }
}

impl From<TransactionsArgs> for TransactionQuery {
    fn from(args: TransactionsArgs) -> Self {
        TransactionQuery {
            limit: args.limit.unwrap_or(10),
            txid_filter: args.txid,
            account_guids: Vec::new(),
            description_filter: args.description,
            memo_filter: args.memo,
            before_filter: to_date(args.before),
            after_filter: to_date(args.after),
        }
    }
}
