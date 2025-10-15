use std::path::PathBuf;

use clap::{ArgAction, Args, Parser, Subcommand, ValueEnum};

/// Root command-line interface for the subtitle translation tool.
#[derive(Debug, Parser)]
#[command(
    name = "taco",
    author,
    version,
    about = "Subtitle translation CLI powered by LLMs",
    long_about = "Translate subtitle files (SRT/VTT/ASS) using LLM providers.\n\
    Precedence: CLI > config file > env > built-in defaults.",
    propagate_version = true
)]
pub struct Cli {
    /// Increase output detail (-v, -vv, -vvv)
    #[arg(short, long, global = true, action = ArgAction::Count)]
    pub verbose: u8,

    /// Path to an override configuration file
    #[arg(short, long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Command to execute
    #[command(subcommand)]
    pub command: Commands,
}

/// Commands supported by the tool.
#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Translate a subtitle file using an LLM
    Translate(TranslateArgs),

    /// Create a default config file
    Init(InitArgs),
}

#[derive(Copy, Clone, Debug, ValueEnum)]
pub enum SubtitleFormat {
    Auto,
    Srt,
    Vtt,
    Ass,
}

/// Arguments for `taco translate`.
#[derive(Debug, Args)]
pub struct TranslateArgs {
    /// Input subtitle file (.srt, .vtt, .ass)
    pub input: PathBuf,

    /// Output file; defaults to input with language suffix
    #[arg(short, long, value_name = "FILE")]
    pub out: Option<PathBuf>,

    /// Source language (e.g., en, zh, ja, or 'auto')
    #[arg(long)]
    pub from: Option<String>,

    /// Target language (e.g., zh, en, ja). If omitted, uses `default.to` from config.
    #[arg(long, value_name = "LANG", help = "Target language (e.g., zh, en, ja). If omitted, uses default.to from config.")]
    pub to: Option<String>,

    /// Subtitle format; defaults to inferring from extension
    #[arg(long, value_enum, default_value_t = SubtitleFormat::Auto)]
    pub format: SubtitleFormat,

    /// LLM provider (e.g., openai, ollama)
    #[arg(long)]
    pub provider: Option<String>,

    /// Model name (e.g., gpt-4o-mini, qwen2.5:7b)
    #[arg(long)]
    pub model: Option<String>,

    /// Max lines per batch
    #[arg(long)]
    pub batch_size: Option<usize>,

    /// Concurrent batch workers
    #[arg(long)]
    pub concurrency: Option<usize>,

    /// Dry run without changing files
    #[arg(long, action = ArgAction::SetTrue)]
    pub dry_run: bool,
}

/// Arguments for `taco init`.
#[derive(Debug, Args)]
pub struct InitArgs {
    /// Config file path to write
    #[arg(long, default_value = "taco.toml")]
    pub file: PathBuf,

    /// Default provider (e.g., openai, ollama)
    #[arg(long, default_value = "openai")]
    pub provider: String,

    /// Default model name
    #[arg(long)]
    pub model: Option<String>,

    /// Default target language
    #[arg(long)]
    pub to: Option<String>,

    /// Default source language
    #[arg(long, default_value = "auto")]
    pub from: String,

    /// Overwrite existing file if present
    #[arg(long, action = ArgAction::SetTrue)]
    pub force: bool,

    /// Print config template to stdout instead of writing a file. Conflicts with --force.
    #[arg(long, action = ArgAction::SetTrue, conflicts_with = "force", long_help = "Only print the generated config template to stdout.\n\
    - Does not write or overwrite any files.\n\
    - Conflicts with --force (since nothing is written).\n\
    - You may still pass --file to preview what would be written.")]
    pub stdout: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn verify_cli() {
        Cli::command().debug_assert();
    }
}
