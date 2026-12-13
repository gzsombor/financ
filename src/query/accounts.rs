use std::fmt;

use anyhow::{Context, Result};
use diesel::prelude::*;

use crate::{
    cli::{DefaultAccountParams, FeeAccountParams, FromAccountParams, TargetAccountParams},
    models::{Account, CommodityInfo},
    schema::commodities,
};

#[derive(Debug)]
pub struct AccountQuery {
    pub limit: i64,
    pub guid_filter: Option<String>,
    pub name_filter: Option<String>,
    pub parent_filter: Option<String>,
    pub type_filter: Option<String>,
    pub parent_name_filter: Option<String>,
    pub commodity_id_filter: Option<String>,
    pub commodity_name_filter: Option<String>,
}

pub(crate) trait ToAccountQuery {
    fn build(&self, limit: Option<i64>) -> AccountQuery;
}

impl ToAccountQuery for DefaultAccountParams {
    fn build(&self, limit: Option<i64>) -> AccountQuery {
        AccountQuery {
            limit: limit.unwrap_or(10),
            guid_filter: self.guid.clone(),
            name_filter: self.name.clone(),
            parent_filter: self.parent_guid.clone(),
            type_filter: self.account_type.clone(),
            parent_name_filter: self.parent_name.clone(),
            commodity_id_filter: self.commodity_id.clone(),
            commodity_name_filter: self.commodity_name.clone(),
        }
    }
}

impl ToAccountQuery for TargetAccountParams {
    fn build(&self, limit: Option<i64>) -> AccountQuery {
        AccountQuery {
            limit: limit.unwrap_or(10),
            guid_filter: self.guid.clone(),
            name_filter: self.name.clone(),
            parent_filter: self.parent_guid.clone(),
            type_filter: self.account_type.clone(),
            parent_name_filter: self.parent_name.clone(),
            commodity_id_filter: self.commodity_id.clone(),
            commodity_name_filter: self.commodity_name.clone(),
        }
    }
}

impl ToAccountQuery for FromAccountParams {
    fn build(&self, limit: Option<i64>) -> AccountQuery {
        AccountQuery {
            limit: limit.unwrap_or(10),
            guid_filter: self.guid.clone(),
            name_filter: self.name.clone(),
            parent_filter: self.parent_guid.clone(),
            type_filter: self.account_type.clone(),
            parent_name_filter: self.parent_name.clone(),
            commodity_id_filter: self.commodity_id.clone(),
            commodity_name_filter: self.commodity_name.clone(),
        }
    }
}

impl ToAccountQuery for FeeAccountParams {
    fn build(&self, limit: Option<i64>) -> AccountQuery {
        AccountQuery {
            limit: limit.unwrap_or(10),
            guid_filter: self.guid.clone(),
            name_filter: self.name.clone(),
            parent_filter: self.parent_guid.clone(),
            type_filter: self.account_type.clone(),
            parent_name_filter: self.parent_name.clone(),
            commodity_id_filter: self.commodity_id.clone(),
            commodity_name_filter: self.commodity_name.clone(),
        }
    }
}

impl AccountQuery {
    pub fn execute(&self, connection: &mut SqliteConnection) -> Result<Vec<Account>> {
        self.execute_with_limit(connection, Some(self.limit))
    }

    /// Executes the query without applying the configured limit.
    pub fn execute_unlimited(&self, connection: &mut SqliteConnection) -> Result<Vec<Account>> {
        self.execute_with_limit(connection, None)
    }

    fn execute_with_limit(
        &self,
        connection: &mut SqliteConnection,
        limit: Option<i64>,
    ) -> Result<Vec<Account>> {
        use crate::schema::accounts;

        let mut query = accounts::table.into_boxed();
        if let Some(ref guid_txt) = self.guid_filter {
            query = query.filter(accounts::guid.like(format!("%{guid_txt}%")));
        }
        if let Some(ref name_txt) = self.name_filter {
            query = query.filter(accounts::name.like(format!("%{name_txt}%")));
        }
        if let Some(ref parent_txt) = self.parent_filter {
            query = query.filter(accounts::parent_guid.like(format!("%{parent_txt}%")));
        }
        if let Some(ref type_txt) = self.type_filter {
            query = query.filter(accounts::account_type.like(format!("%{type_txt}%")));
        }
        if let Some(ref parent_name_txt) = self.parent_name_filter {
            let subquery = accounts::table
                .filter(accounts::name.like(format!("%{parent_name_txt}%")))
                .select(accounts::guid.nullable())
                .into_boxed();
            query = query.filter(accounts::parent_guid.eq_any(subquery));
        }
        if let Some(ref commodity_id) = self.commodity_id_filter {
            query = query.filter(accounts::commodity_guid.like(format!("%{commodity_id}%")));
        }
        if let Some(ref commodity_name) = self.commodity_name_filter {
            let pattern = format!("%{commodity_name}%");
            let subquery = commodities::table
                .filter(
                    commodities::fullname
                        .like(pattern.clone())
                        .or(commodities::mnemonic.like(pattern)),
                )
                .select(commodities::guid.nullable())
                .into_boxed();
            query = query.filter(accounts::commodity_guid.eq_any(subquery));
        }

        if let Some(limit) = limit {
            query
                .limit(limit)
                .load::<Account>(connection)
                .context("Error loading accounts")
        } else {
            query
                .load::<Account>(connection)
                .context("Error loading accounts")
        }
    }

    #[must_use]
    pub fn has_filters(&self) -> bool {
        self.guid_filter.is_some()
            || self.name_filter.is_some()
            || self.parent_filter.is_some()
            || self.type_filter.is_some()
            || self.parent_name_filter.is_some()
            || self.commodity_id_filter.is_some()
            || self.commodity_name_filter.is_some()
    }

    pub fn execute_and_display(&self, connection: &mut SqliteConnection) -> Result<()> {
        let results = self.execute(connection)?;
        println!("Displaying {} accounts", results.len());
        let commodities = CommodityInfo::resolve_for_accounts(connection, &results)?;
        for account in &results {
            let commodity = account
                .commodity_guid
                .as_ref()
                .and_then(|g| commodities.get(g));
            account.display(commodity);
        }
        Ok(())
    }

    pub fn get_one(
        &self,
        connection: &mut SqliteConnection,
        show_warning: bool,
    ) -> Result<Option<Account>> {
        let mut account_list = self.execute(connection)?;
        if account_list.len() != 1 {
            if show_warning {
                println!(
                    "Account filter should pick only one account, found: {} (filter: {})",
                    account_list.len(),
                    self
                );
                let commodities = CommodityInfo::resolve_for_accounts(connection, &account_list)?;
                for acc in &account_list {
                    let commodity = acc.commodity_guid.as_ref().and_then(|g| commodities.get(g));
                    acc.display(commodity);
                }
            }
            return Ok(None);
        }
        Ok(account_list.pop())
    }
}

impl fmt::Display for AccountQuery {
    // This trait requires `fmt` with this exact signature.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Write strictly the first element into the supplied output
        // stream: `f`. Returns `fmt::Result` which indicates whether the
        // operation succeeded or failed. Note that `write!` uses syntax which
        // is very similar to `println!`.
        write!(f, "limit:{}", self.limit)?;
        if let Some(ref guid_filter) = self.guid_filter {
            write!(f, " guid-filter:{guid_filter}")?;
        }
        if let Some(ref name_filter) = self.name_filter {
            write!(f, " name-filter:{name_filter}")?;
        }
        if let Some(ref parent_filter) = self.parent_filter {
            write!(f, " parent-filter:{parent_filter}")?;
        }
        if let Some(ref type_filter) = self.type_filter {
            write!(f, " type-filter:{type_filter}")?;
        }
        if let Some(ref parent_name_filter) = self.parent_name_filter {
            write!(f, " parent-name-filter:{parent_name_filter}")?;
        }
        if let Some(ref commodity_id_filter) = self.commodity_id_filter {
            write!(f, " commodity-id-filter:{commodity_id_filter}")?;
        }
        if let Some(ref commodity_name_filter) = self.commodity_name_filter {
            write!(f, " commodity-name-filter:{commodity_name_filter}")?;
        }
        Ok(())
    }
}
