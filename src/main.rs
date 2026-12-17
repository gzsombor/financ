#![recursion_limit = "128"]
#![allow(proc_macro_derive_resolution_fallback)]

#[macro_use]
extern crate diesel;
extern crate dotenv;
#[macro_use]
extern crate clap;
extern crate calamine;
extern crate chrono;
extern crate console;
extern crate guid_create;
extern crate regex;
#[macro_use]
extern crate anyhow;

mod cli;
pub mod correlator;
mod dbmodifier;
mod external_models;
mod formats;
pub mod models;
mod query;
pub mod schema;
mod sheets;
pub mod utils;

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{CommandFactory, Parser};
use clap_complete::{Shell, generate};
use cli::{
    Commands, CommoditiesArgs, CorrelateArgs, EvalScriptArgs, ListAccountsArgs, TransactionsArgs,
};
use console::{Term, style};

use crate::cli::Cli;
use crate::correlator::CorrelationCommand;
use crate::external_models::{Matching, SheetDefinition};
use crate::formats::{SheetFormat, build_rhai_engine};
use crate::query::accounts::ToAccountQuery;
use crate::query::currencies::CommoditiesQuery;
use crate::query::transactions::{MoveMode, TransactionQuery};
use crate::utils::establish_connection;

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::ListAccounts(args) => handle_list_accounts(&args).map(|_| ()),
        Commands::Transactions(args) => handle_list_entries(args).map(|_| ()),
        Commands::Commodities(args) => handle_commodities(args).map(|_| ()),
        Commands::Correlate(args) => handle_correlate(args).map(|_| ()),
        Commands::EvalScript(args) => handle_eval_script(args).map(|_| ()),
        Commands::Completions { shell } => {
            handle_shell_completions(shell);
            Ok(())
        }
    }
}

fn handle_shell_completions(shell: Shell) -> usize {
    let mut cmd = Cli::command();
    eprintln!("Generating completion file for {shell:?}...");
    generate(shell, &mut cmd, "financ", &mut io::stdout());
    0
}

fn handle_list_accounts(args: &ListAccountsArgs) -> Result<usize> {
    let mut connection = establish_connection()?;
    let q = args.account.build(args.limit);
    q.execute_and_display(&mut connection)?;
    Ok(0)
}

fn handle_list_entries(args: TransactionsArgs) -> Result<usize> {
    let term = Term::stdout();

    if args.move_split && args.move_opposite_split {
        return Err(anyhow!(
            "Cannot use --move-split and --move-opposite-split together"
        ));
    }

    let mut connection = establish_connection()?;
    let account_query = args.account.build(None);
    let move_mode = if args.move_split {
        Some(MoveMode::SelectedSplits)
    } else if args.move_opposite_split {
        Some(MoveMode::OppositeSplit)
    } else {
        None
    };
    let move_target_account = if let Some(mode) = move_mode {
        let target_account_query = args.target_account.build(None);
        let mut target_accounts = target_account_query.execute(&mut connection)?;
        if target_accounts.len() == 1 {
            target_accounts.pop()
        } else {
            let reason = if target_accounts.is_empty() {
                "no account matches the filter"
            } else {
                "more than one account matches the filter"
            };
            let mode_name = match mode {
                MoveMode::SelectedSplits => "move-split",
                MoveMode::OppositeSplit => "move-opposite-split",
            };
            term.write_line(&format!(
                "Unable to determine the target account for the {mode_name} command: {reason} (filter: {})",
                style(&target_account_query).red()
            ))?;
            return Err(anyhow!(
                "Target account missing ({reason}), command: {target_account_query}!"
            ));
        }
    } else {
        None
    };

    let mut transaction_query = TransactionQuery::from(args);

    if account_query.has_filters() {
        let accounts = account_query.execute_unlimited(&mut connection)?;
        if accounts.is_empty() {
            term.write_line(&format!(
                "No account matches the filter (filter: {})",
                style(&account_query).red()
            ))?;
            return Ok(0);
        }

        if move_mode.is_some() && accounts.len() != 1 {
            let mode_name = match move_mode {
                Some(MoveMode::SelectedSplits) => "Move-split",
                Some(MoveMode::OppositeSplit) => "Move-opposite-split",
                None => "Move",
            };
            term.write_line(&format!(
                "{mode_name} requires exactly one source account, but {} accounts match the filter (filter: {})",
                style(accounts.len()).red(),
                style(&account_query).red()
            ))?;
            return Err(anyhow!(
                "{mode_name} requires exactly one source account, {} found, command: {account_query}!",
                accounts.len()
            ));
        }

        if let Some(target_account) = &move_target_account
            && accounts.len() == 1
            && target_account.commodity_guid != accounts[0].commodity_guid
        {
            term.write_line(&format!(
                "The two account has different commodities, unable to transfer between: {} - {}",
                style(&accounts[0]).red(),
                style(target_account).red()
            ))?;
            return Err(anyhow!(
                "Different commodities: from account={} target account={target_account}!",
                accounts[0]
            ));
        }

        if accounts.len() == 1 {
            term.write_line(&format!(
                "Listing transactions in {}",
                style(&accounts[0]).blue()
            ))?;
        } else {
            term.write_line(&format!(
                "Listing transactions in {} accounts matching filter: {}",
                style(accounts.len()).cyan(),
                account_query
            ))?;
        }

        transaction_query = transaction_query
            .with_account_ids(accounts.into_iter().map(|account| account.guid).collect());
    } else if move_mode.is_some() {
        let mode_name = match move_mode {
            Some(MoveMode::SelectedSplits) => "move-split",
            Some(MoveMode::OppositeSplit) => "move-opposite-split",
            None => "move",
        };
        return Err(anyhow!(
            "{mode_name} requires an account filter to select the source splits"
        ));
    } else {
        term.write_line("Listing transactions")?;
    }

    // term.write_line(&format!("Limit is {}", style(q.limit).red()))?;
    transaction_query.execute_and_process(
        &mut connection,
        move_target_account.as_ref(),
        move_mode,
        &term,
    )
}

fn handle_commodities(cmd: CommoditiesArgs) -> Result<usize> {
    let mut connection = establish_connection()?;
    let q = CommoditiesQuery::from(cmd);
    q.execute_and_display(&mut connection)
}

fn handle_correlate(cmd: CorrelateArgs) -> Result<usize> {
    let mut connection = establish_connection()?;
    let matching = if cmd.by_booking_date {
        Matching::ByBooking
    } else {
        Matching::BySpending
    };

    let term = Term::stdout();
    let mut correlation_command = CorrelationCommand {
        input_file: cmd.input,
        sheet_name: cmd.sheet_name,
        matching,
        verbose: cmd.verbose,
        list_extra_transactions: cmd.list_extra_transactions,
        account_query: cmd.account.build(None),
        counterparty_account_query: cmd.from_account.build(None),
        fee_account_query: cmd.fee_account.build(None),
    };

    let format = if cmd.rhai_scripts.is_empty() {
        cmd.format
            .clone()
            .and_then(|x| SheetFormat::new(&x))
            .with_context(|| format!("Unknown format:'{}'!", cmd.format.unwrap_or_default()))?
    } else {
        load_rhai_format(&cmd.rhai_scripts)?
    };
    correlation_command.execute(&mut connection, &term, &format)
}

fn handle_eval_script(args: EvalScriptArgs) -> Result<usize> {
    let term = Term::stdout();
    let format = load_rhai_format(&args.rhai_scripts)?;

    let mut sheet_definition = SheetDefinition::new(&args.input)?;
    let external_transactions =
        sheet_definition.load(args.sheet_name, Matching::ByBooking, &format, &term)?;
    let shown = external_transactions.0.len().min(args.limit);
    for transaction in external_transactions.0.iter().take(args.limit) {
        term.write_line(&format!(" - {}", style(transaction).cyan()))?;
    }
    term.write_line(&format!(
        "Parsed {} {}",
        style(&external_transactions.0.len()).cyan(),
        style("transactions").blue()
    ))?;
    if shown < external_transactions.0.len() {
        term.write_line(&format!(
            "Showing {} {}",
            style(&shown).cyan(),
            style("transactions").blue()
        ))?;
    }
    Ok(0)
}

fn load_rhai_format(rhai_scripts: &[PathBuf]) -> Result<SheetFormat> {
    let engine = build_rhai_engine();
    let mut ast = engine.compile(
        "fn parse_sheet_row(row) { new_external_transaction(None, None, None, None, None, None, None, None, None) }",
    )?;
    for script_path in rhai_scripts {
        let script_content = fs::read_to_string(script_path).with_context(|| {
            format!("Failed to read Rhai script from {}", script_path.display())
        })?;
        let compiled_script = engine.compile(script_content).with_context(|| {
            format!(
                "Failed to compile Rhai script from {}",
                script_path.display()
            )
        })?;
        ast = ast.merge(&compiled_script);
    }
    Ok(SheetFormat::new_rhai(ast, "parse_sheet_row".to_string()))
}
