use clap::{Parser, Subcommand};
use clap_complete::Shell;
use std::path::PathBuf;

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
#[command(propagate_version = true)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    ListAccounts(ListAccountsArgs),
    Transactions(TransactionsArgs),
    Correlate(CorrelateArgs),
    EvalScript(EvalScriptArgs),
    Commodities(CommoditiesArgs),
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },
}

#[derive(Args)]
pub struct ListAccountsArgs {
    // Limit number of accounts
    #[arg(long = "limit", short = 'l')]
    pub limit: Option<i64>,

    #[command(flatten)]
    pub account: DefaultAccountParams,
}

#[derive(Args)]
pub struct TransactionsArgs {
    // Limit number of splits
    #[arg(long = "limit", short = 'l')]
    pub limit: Option<i64>,

    // Splits with the given transaction id
    #[arg(long = "transaction-id", short = 'x')]
    pub txid: Option<String>,

    // Splits before the given date in yyyy-mm-dd format
    #[arg(long = "before", short = 'b')]
    pub before: Option<String>,

    // Splits after the given date in yyyy-mm-dd format
    #[arg(long = "after", short = 'f')]
    pub after: Option<String>,

    // Splits with the given memo
    #[arg(long = "memo", short = 'e')]
    pub memo: Option<String>,

    // Splits with the given description
    #[arg(long = "description", short = 'd')]
    pub description: Option<String>,

    // Move the found splits to the target account
    #[arg(long = "move-split", short = 'm')]
    pub move_split: bool,

    // Move the single opposite split in each matched transaction to the target account
    #[arg(long = "move-opposite-split")]
    pub move_opposite_split: bool,

    #[command(flatten)]
    pub account: DefaultAccountParams,
    #[command(flatten)]
    pub target_account: TargetAccountParams,
}

#[derive(Args)]
pub struct CorrelateArgs {
    // The file which contains a list of transaction to correlate
    #[arg(long = "input", short = 'i', value_parser = non_empty_string)]
    pub input: String,

    // The name of the sheet
    #[arg(long = "sheet-name", short = 's')]
    pub sheet_name: Option<String>,

    // The format of the sheet
    #[arg(long = "format", short = 'f')]
    pub format: Option<String>,

    // Rhai scripts to load for custom parsing
    #[arg(long = "rhai-script", short = 'r')]
    pub rhai_scripts: Vec<PathBuf>,

    // Match transactions by the booking date
    #[arg(long = "by-booking-date", short = 'd')]
    pub by_booking_date: bool,

    // List extra transactions not found in the external source
    #[arg(long = "list-extra-transactions", short = 'X')]
    pub list_extra_transactions: bool,

    // Verbose logging
    #[arg(long = "verbose", short = 'v')]
    pub verbose: bool,

    #[command(flatten)]
    pub account: DefaultAccountParams,

    #[command(flatten)]
    pub from_account: FromAccountParams,

    #[command(flatten)]
    pub fee_account: FeeAccountParams,
}

#[derive(Args)]
pub struct EvalScriptArgs {
    // The file which contains the spreadsheet to evaluate the script against
    #[arg(long = "input", short = 'i', value_parser = non_empty_string)]
    pub input: String,

    // The name of the sheet
    #[arg(long = "sheet-name", short = 's')]
    pub sheet_name: Option<String>,

    // Rhai scripts to load for custom parsing
    #[arg(long = "rhai-script", short = 'r')]
    pub rhai_scripts: Vec<PathBuf>,

    // Limit number of shown transactions
    #[arg(long = "limit", short = 'l', default_value_t = 10)]
    pub limit: usize,
}

#[derive(Args)]
pub struct CommoditiesArgs {
    // List only a given type of commodities
    #[arg(long = "commodity-type", short = 'c')]
    pub commodity_type: Option<String>,

    // List only commodities with the given name
    #[arg(long = "name", short = 'n')]
    pub name: Option<String>,

    // Limit number of commodities
    #[arg(long = "limit", short = 'l')]
    pub limit: Option<i64>,
}

#[derive(Args)]
pub struct DefaultAccountParams {
    #[arg(long = "account-name", short = 'n', id = "account_name")]
    pub name: Option<String>,
    #[arg(long = "account-parent", short = 'p', id = "account_parent")]
    pub parent_guid: Option<String>,
    #[arg(long = "account-guid", short = 'g', id = "account_guid")]
    pub guid: Option<String>,
    #[arg(long = "account-type", short = 't', id = "account_type")]
    pub account_type: Option<String>,
    #[arg(long = "commodity-id", short = 'o', id = "account_commodity_id")]
    pub commodity_id: Option<String>,
    #[arg(long = "commodity-name", short = 'c', id = "account_commodity_name")]
    pub commodity_name: Option<String>,

    #[arg(long = "account-parent-name", id = "account_parent_name")]
    pub parent_name: Option<String>,
}

#[derive(Args)]
pub struct TargetAccountParams {
    #[arg(long = "target-account-name", short = 'r', id = "target_account_name")]
    pub name: Option<String>,
    #[arg(
        long = "target-account-parent",
        short = 'P',
        id = "target_account_parent"
    )]
    pub parent_guid: Option<String>,
    #[arg(long = "target-account-guid", short = 'G', id = "target_account_guid")]
    pub guid: Option<String>,
    #[arg(long = "target-account-type", short = 'T', id = "target_account_type")]
    pub account_type: Option<String>,
    #[arg(long = "target-parent-name", id = "target_parent_name")]
    pub parent_name: Option<String>,
    #[arg(long = "target-commodity-id", id = "target_commodity_id")]
    pub commodity_id: Option<String>,
    #[arg(long = "target-commodity-name", id = "target_commodity_name")]
    pub commodity_name: Option<String>,
}

#[derive(Args)]
pub struct FeeAccountParams {
    #[arg(long = "fee-account-name", short = 'E', id = "fee_account_name")]
    pub name: Option<String>,
    #[arg(long = "fee-account-parent", short = 'R', id = "fee_account_parent")]
    pub parent_guid: Option<String>,
    #[arg(long = "fee-account-guid", short = 'U', id = "fee_account_guid")]
    pub guid: Option<String>,
    #[arg(long = "fee-account-type", short = 'Y', id = "fee_account_type")]
    pub account_type: Option<String>,
    #[arg(long = "fee-parent-name", id = "fee_parent_name")]
    pub parent_name: Option<String>,
    #[arg(long = "fee-commodity-id", id = "fee_commodity_id")]
    pub commodity_id: Option<String>,
    #[arg(long = "fee-commodity-name", id = "fee_commodity_name")]
    pub commodity_name: Option<String>,
}

#[derive(Args)]
pub struct FromAccountParams {
    #[arg(long = "from-account-name", short = 'N', id = "from_account_name")]
    pub name: Option<String>,
    #[arg(long = "from-account-parent", short = 'P', id = "from_account_parent")]
    pub parent_guid: Option<String>,
    #[arg(long = "from-account-guid", short = 'G', id = "from_account_guid")]
    pub guid: Option<String>,
    #[arg(long = "from-account-type", short = 'T', id = "from_account_type")]
    pub account_type: Option<String>,
    #[arg(long = "from-parent-name", id = "from_parent_name")]
    pub parent_name: Option<String>,
    #[arg(long = "from-commodity-id", id = "from_commodity_id")]
    pub commodity_id: Option<String>,
    #[arg(long = "from-commodity-name", id = "from_commodity_name")]
    pub commodity_name: Option<String>,
}

fn non_empty_string(s: &str) -> Result<String, String> {
    if s.is_empty() {
        Err(String::from("Input parameter cannot be an empty string"))
    } else {
        Ok(s.to_string())
    }
}
