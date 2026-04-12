use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

use crate::core::config::Config;
use crate::core::models::FetchOptions;
use crate::core::patent_search::{PatentSearch, PatentSearcher};
use crate::mcp;

#[derive(Parser)]
#[command(name = "jplatpat-cli")]
#[command(author, version = env!("CARGO_PKG_VERSION"), about = "A CLI for fetching patents from J-PlatPat", long_about = include_str!("../../README.md"))]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(clap::Args, Debug)]
pub struct FetchArgs {
    /// Patent number (e.g., 7000001, 2024-123456)
    pub patent_id: String,

    /// Run with visible browser window (default is headless)
    #[arg(long, default_value_t = false)]
    pub head: bool,

    /// Enable debug output (shows Chrome logs)
    #[arg(long, default_value_t = false)]
    pub debug: bool,

    /// Enable verbose output (shows detailed progress)
    #[arg(long, default_value_t = false)]
    pub verbose: bool,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Fetch a specific patent by ID
    Fetch {
        #[command(flatten)]
        args: FetchArgs,
    },
    /// Configure the CLI
    Config {
        /// Set the path to the browser executable
        #[arg(long)]
        set_browser: Option<PathBuf>,
    },
    /// Start MCP server
    Mcp,
}

pub async fn run() -> Result<()> {
    let cli = Cli::parse();
    run_app(cli).await
}

pub async fn run_app(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Mcp => {
            mcp::run().await?;
        }
        Commands::Config { set_browser } => {
            let mut config = Config::load()?;
            if let Some(path) = set_browser {
                config.browser_path = Some(path);
                config.save()?;
                println!("Browser path updated.");
            } else {
                println!("Current configuration:");
                println!("{:#?}", config);
            }
        }
        Commands::Fetch { args } => {
            let config = Config::load()?;
            let (browser_path, chrome_args) = config.resolve();
            let searcher = PatentSearcher::new(
                browser_path,
                !args.head,
                args.debug,
                args.verbose,
                chrome_args,
            )
            .await?;

            let options = FetchOptions { patent_number: args.patent_id.clone(), language: None };

            let patent = searcher.fetch(&options).await?;
            let json = serde_json::to_string_pretty(&patent)?;
            println!("{}", json);
        }
    }

    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parsing() {
        let cli = Cli::try_parse_from(["jplatpat-cli", "fetch", "7000001"]);
        assert!(cli.is_ok());

        let cli = Cli::try_parse_from(["jplatpat-cli", "fetch", "2024-123456", "--verbose"]);
        assert!(cli.is_ok());

        let cli =
            Cli::try_parse_from(["jplatpat-cli", "config", "--set-browser", "/path/to/browser"]);
        assert!(cli.is_ok());
    }

    #[tokio::test]
    async fn test_run_app_config_list() {
        let cli =
            Cli::try_parse_from(["jplatpat-cli", "config"]).expect("Cli parsing success in test");
        let res = run_app(cli).await;
        assert!(res.is_ok());
    }

    #[tokio::test]
    async fn test_run_app_config_set() {
        let temp_dir = tempfile::tempdir().expect("Cli parsing success in test");
        let browser_path = temp_dir.path().join("browser");
        let cli = Cli::try_parse_from([
            "jplatpat-cli",
            "config",
            "--set-browser",
            browser_path.to_str().expect("Valid UTF-8 path"),
        ])
        .expect("Cli parsing success in test");

        unsafe {
            std::env::set_var("HOME", temp_dir.path());
            std::env::set_var("XDG_CONFIG_HOME", temp_dir.path());
            std::env::set_var("APPDATA", temp_dir.path());
            std::env::set_var("USERPROFILE", temp_dir.path());
        }

        let res = run_app(cli).await;
        assert!(res.is_ok());

        let config = Config::load().expect("Failed to load config");
        assert_eq!(config.browser_path, Some(browser_path));
    }
}
