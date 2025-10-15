mod cli;
mod config;
mod providers;
#[cfg(test)]
mod test_support;

use std::process::ExitCode;

use anyhow::{anyhow, Context, Result};
use clap::Parser;

use crate::cli::{Cli, Commands, InitArgs, TranslateArgs};
use crate::config as app_config;

fn main() -> ExitCode {
    let cli = Cli::parse();

    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Error: {}", err);
            for (i, cause) in err.chain().skip(1).enumerate() {
                eprintln!("  {}: {}", i + 1, cause);
            }
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    if cli.verbose > 0 {
        eprintln!("Verbose mode enabled (level {})", cli.verbose);
    }

    let (cfg, cfg_path) = app_config::load(cli.config.as_deref()).context("loading configuration")?;
    if let Some(path) = cfg_path.as_ref() {
        eprintln!("Using configuration from {}", path.display());
    }

    match cli.command {
        Commands::Translate(args) => handle_translate(&cfg, args).context("translate command failed"),
        Commands::Init(args) => handle_init(args).context("init command failed"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ResolvedTranslate {
    provider: String,
    model: Option<String>,
    from: String,
    to: String,
    batch_size: usize,
    concurrency: usize,
}

fn resolve_translate(cfg: &app_config::Config, args: &TranslateArgs) -> Result<ResolvedTranslate> {
    let default = cfg.default.as_ref();
    let provider = args
        .provider
        .clone()
        .or_else(|| default.and_then(|d| d.provider.clone()))
        .unwrap_or_else(|| "openai".to_string());
    let model = args
        .model
        .clone()
        .or_else(|| default.and_then(|d| d.model.clone()));
    let from = args
        .from
        .clone()
        .or_else(|| default.and_then(|d| d.from.clone()))
        .unwrap_or_else(|| "auto".to_string());
    let to = args
        .to
        .clone()
        .or_else(|| default.and_then(|d| d.to.clone()))
        .ok_or_else(|| anyhow!("target language not specified. Provide --to or set [default].to in config."))?;
    let batch_size = args
        .batch_size
        .or_else(|| default.and_then(|d| d.batch_size))
        .unwrap_or(16);
    let concurrency = args
        .concurrency
        .or_else(|| default.and_then(|d| d.concurrency))
        .unwrap_or(4);

    Ok(ResolvedTranslate {
        provider,
        model,
        from,
        to,
        batch_size,
        concurrency,
    })
}

fn handle_translate(cfg: &app_config::Config, args: TranslateArgs) -> Result<()> {
    let resolved = resolve_translate(cfg, &args).context("resolving translate options")?;
    println!(
        "Translating '{}' -> out={:?}, from={}, to={}, format={:?}, provider={}, model={:?}, batch_size={}, concurrency={}, dry_run={}",
        args.input.display(),
        args.out.as_ref().map(|p| p.display().to_string()),
        resolved.from,
        resolved.to,
        args.format,
        resolved.provider,
        resolved.model,
        resolved.batch_size,
        resolved.concurrency,
        args.dry_run
    );
    Ok(())
}

#[cfg(test)]
mod merge_tests {
    use super::*;
    use crate::cli::SubtitleFormat;
    use std::path::PathBuf;

    fn make_args(
        provider: Option<&str>,
        model: Option<&str>,
        from: Option<&str>,
        to: Option<&str>,
        batch_size: Option<usize>,
        concurrency: Option<usize>,
    ) -> TranslateArgs {
        TranslateArgs {
            input: PathBuf::from("in.srt"),
            out: None,
            from: from.map(|s| s.to_string()),
            to: to.map(|s| s.to_string()),
            format: SubtitleFormat::Auto,
            provider: provider.map(|s| s.to_string()),
            model: model.map(|s| s.to_string()),
            batch_size,
            concurrency,
            dry_run: true,
        }
    }

    fn cfg(
        provider: Option<&str>,
        model: Option<&str>,
        from: Option<&str>,
        to: Option<&str>,
        batch_size: Option<usize>,
        concurrency: Option<usize>,
    ) -> app_config::Config {
        app_config::Config {
            default: Some(app_config::DefaultSection {
                provider: provider.map(|s| s.to_string()),
                model: model.map(|s| s.to_string()),
                from: from.map(|s| s.to_string()),
                to: to.map(|s| s.to_string()),
                batch_size,
                concurrency,
            }),
            providers: None,
        }
    }

    #[test]
    fn config_applies_when_cli_missing() {
        let cfg = cfg(Some("ollama"), Some("qwen"), Some("en"), Some("ja"), Some(8), Some(2));
        let args = make_args(None, None, None, Some("zh"), None, None);
        let r = resolve_translate(&cfg, &args).unwrap();
        assert_eq!(r.provider, "ollama");
        assert_eq!(r.model.as_deref(), Some("qwen"));
        assert_eq!(r.from, "en");
        assert_eq!(r.to, "zh");
        assert_eq!(r.batch_size, 8);
        assert_eq!(r.concurrency, 2);
    }

    #[test]
    fn cli_overrides_config() {
        let cfg = cfg(Some("openai"), Some("gpt-4o"), Some("en"), None, Some(16), Some(4));
        let args = make_args(Some("ollama"), Some("qwen"), Some("fr"), Some("ja"), Some(3), Some(5));
        let r = resolve_translate(&cfg, &args).unwrap();
        assert_eq!(r.provider, "ollama");
        assert_eq!(r.model.as_deref(), Some("qwen"));
        assert_eq!(r.from, "fr");
        assert_eq!(r.to, "ja");
        assert_eq!(r.batch_size, 3);
        assert_eq!(r.concurrency, 5);
    }

    #[test]
    fn defaults_apply_when_missing_everywhere() {
        let cfg = app_config::Config::default();
        let args = make_args(None, None, None, Some("de"), None, None);
        let r = resolve_translate(&cfg, &args).unwrap();
        assert_eq!(r.provider, "openai");
        assert_eq!(r.model, None);
        assert_eq!(r.from, "auto");
        assert_eq!(r.to, "de");
        assert_eq!(r.batch_size, 16);
        assert_eq!(r.concurrency, 4);
    }

    #[test]
    fn model_merged_cli_overrides_config() {
        let cfg = cfg(Some("openai"), Some("gpt-4o"), Some("auto"), None, None, None);
        let args = make_args(None, None, None, Some("en"), None, None);
        let r = resolve_translate(&cfg, &args).unwrap();
        assert_eq!(r.model.as_deref(), Some("gpt-4o"));

        let args2 = make_args(None, Some("other"), None, Some("en"), None, None);
        let r2 = resolve_translate(&cfg, &args2).unwrap();
        assert_eq!(r2.model.as_deref(), Some("other"));
    }

    #[test]
    fn partial_mix_of_config_and_cli() {
        let cfg = cfg(Some("ollama"), None, Some("ja"), None, Some(10), None);
        let args = make_args(None, Some("mistral"), None, Some("zh"), Some(99), None);
        let r = resolve_translate(&cfg, &args).unwrap();
        assert_eq!(r.provider, "ollama"); // from config
        assert_eq!(r.model.as_deref(), Some("mistral")); // CLI
        assert_eq!(r.from, "ja"); // from config
        assert_eq!(r.batch_size, 99); // CLI
        assert_eq!(r.concurrency, 4); // default
    }

    #[test]
    fn config_to_used_when_cli_missing() {
        let cfg = cfg(None, None, None, Some("it"), None, None);
        let args = make_args(None, None, None, None, None, None);
        let r = resolve_translate(&cfg, &args).unwrap();
        assert_eq!(r.to, "it");
    }

    #[test]
    fn error_when_to_missing_in_both() {
        let cfg = app_config::Config::default();
        let args = make_args(None, None, None, None, None, None);
        let err = resolve_translate(&cfg, &args).unwrap_err();
        assert!(err.to_string().contains("target language"));
    }
}

#[cfg(test)]
mod cli_e2e_tests {
    use super::*;
    use clap::Parser;
    use std::{env, fs};
    // unique_temp_dir provided by test_support
    use crate::test_support::{test_lock, unique_temp_dir};

    #[test]
    fn parse_translate_with_config_defaults() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let tmp = unique_temp_dir("taco_cli_e2e1");
        let cfg_path = tmp.join("taco.toml");
        let input_path = tmp.join("input.srt");
        fs::write(&cfg_path, r#"
[default]
provider = "openai"
model = "gpt-4o-mini"
from = "en"
batch_size = 32
concurrency = 7
"#).unwrap();

        let argv = vec![
            "taco".to_string(),
            "--config".to_string(),
            cfg_path.to_string_lossy().to_string(),
            "translate".to_string(),
            input_path.to_string_lossy().to_string(),
            "--to".to_string(),
            "zh".to_string(),
        ];

        let cli = Cli::try_parse_from(argv).expect("CLI parse should succeed");
        match &cli.command {
            Commands::Translate(t) => {
                let (cfg, _) = app_config::load(cli.config.as_deref()).unwrap();
                let resolved = super::resolve_translate(&cfg, t).unwrap();
                assert_eq!(resolved.provider, "openai");
                assert_eq!(resolved.model.as_deref(), Some("gpt-4o-mini"));
                assert_eq!(resolved.from, "en");
                assert_eq!(resolved.to, "zh");
                assert_eq!(resolved.batch_size, 32);
                assert_eq!(resolved.concurrency, 7);
            }
            _ => panic!("expected translate command"),
        }
    }

    #[test]
    fn parse_translate_cli_overrides_config() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let tmp = unique_temp_dir("taco_cli_e2e2");
        let cfg_path = tmp.join("taco.toml");
        let input_path = tmp.join("input.srt");
        fs::write(&cfg_path, r#"
[default]
provider = "openai"
model = "gpt-4o-mini"
from = "en"
batch_size = 32
concurrency = 7
"#).unwrap();

        let argv = vec![
            "taco".to_string(),
            "--config".to_string(),
            cfg_path.to_string_lossy().to_string(),
            "translate".to_string(),
            input_path.to_string_lossy().to_string(),
            "--to".to_string(),
            "ja".to_string(),
            "--provider".to_string(),
            "ollama".to_string(),
            "--batch-size".to_string(),
            "3".to_string(),
        ];

        let cli = Cli::try_parse_from(argv).expect("CLI parse should succeed");
        match &cli.command {
            Commands::Translate(t) => {
                let (cfg, _) = app_config::load(cli.config.as_deref()).unwrap();
                let resolved = super::resolve_translate(&cfg, t).unwrap();
                assert_eq!(resolved.provider, "ollama"); // CLI overrides
                assert_eq!(resolved.model.as_deref(), Some("gpt-4o-mini")); // from config
                assert_eq!(resolved.from, "en"); // from config
                assert_eq!(resolved.to, "ja"); // CLI required arg
                assert_eq!(resolved.batch_size, 3); // CLI overrides
                assert_eq!(resolved.concurrency, 7); // from config
            }
            _ => panic!("expected translate command"),
        }
    }

    #[test]
    fn parse_translate_uses_cwd_config_when_no_flag() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cli_e2e3");
        fs::write(tmp.join("taco.toml"), r#"
[default]
provider = "ollama"
from = "ja"
batch_size = 5
"#).unwrap();
        env::set_current_dir(&tmp).unwrap();

        let argv = vec![
            "taco", "translate", "input.srt", "--to", "zh"
        ];
        let cli = Cli::try_parse_from(argv).expect("parse ok");
        let (cfg, src) = app_config::load(cli.config.as_deref()).unwrap();
        assert_eq!(src.unwrap().canonicalize().unwrap(), tmp.join("taco.toml").canonicalize().unwrap());
        match &cli.command {
            Commands::Translate(t) => {
                let resolved = super::resolve_translate(&cfg, t).unwrap();
                assert_eq!(resolved.provider, "ollama");
                assert_eq!(resolved.from, "ja");
                assert_eq!(resolved.batch_size, 5);
                assert_eq!(resolved.to, "zh");
            }
            _ => panic!("expected translate"),
        }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn parse_translate_defaults_without_any_config() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cli_e2e4");
        env::set_current_dir(&tmp).unwrap();

        let argv = vec![
            "taco", "translate", "input.srt", "--to", "de"
        ];
        let cli = Cli::try_parse_from(argv).expect("parse ok");
        let (cfg, src) = app_config::load(cli.config.as_deref()).unwrap();
        assert!(src.is_none());
        match &cli.command {
            Commands::Translate(t) => {
                let resolved = super::resolve_translate(&cfg, t).unwrap();
                assert_eq!(resolved.provider, "openai");
                assert_eq!(resolved.from, "auto");
                assert_eq!(resolved.batch_size, 16);
                assert_eq!(resolved.concurrency, 4);
                assert_eq!(resolved.to, "de");
            }
            _ => panic!("expected translate"),
        }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn parse_translate_explicit_config_overrides_cwd() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let old_cwd = env::current_dir().unwrap();
        let base = unique_temp_dir("taco_cli_e2e5");
        fs::write(base.join("taco.toml"), "[default]\nprovider=\"openai\"\n").unwrap();
        env::set_current_dir(&base).unwrap();

        let custom_dir = unique_temp_dir("taco_cli_e2e5_custom");
        let custom = custom_dir.join("taco.toml");
        fs::write(&custom, "[default]\nprovider=\"ollama\"\n").unwrap();

        let custom_lossy = custom.to_string_lossy().to_string();
        let argv = vec![
            "taco",
            "--config", &custom_lossy,
            "translate", "input.srt", "--to", "it"
        ];
        let cli = Cli::try_parse_from(argv).expect("parse ok");
        let (cfg, src) = app_config::load(cli.config.as_deref()).unwrap();
        assert_eq!(src.unwrap().canonicalize().unwrap(), custom.canonicalize().unwrap());
        match &cli.command {
            Commands::Translate(t) => {
                let resolved = super::resolve_translate(&cfg, t).unwrap();
                assert_eq!(resolved.provider, "ollama");
                assert_eq!(resolved.to, "it");
            }
            _ => panic!("expected translate"),
        }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn parse_translate_errors_missing_to() {
        // no --to and no config default.to
        let argv = vec!["taco", "translate", "input.srt"]; // no --to
        let cli = Cli::try_parse_from(argv).expect("parse ok");
        let (cfg, _) = app_config::load(cli.config.as_deref()).unwrap();
        match &cli.command {
            Commands::Translate(t) => {
                let err = super::resolve_translate(&cfg, t).unwrap_err();
                assert!(err.to_string().contains("target language"));
            }
            _ => panic!("expected translate"),
        }
    }

    #[test]
    fn parse_translate_errors_invalid_batch_size() {
        let argv = vec!["taco", "translate", "input.srt", "--to", "en", "--batch-size", "abc"]; // invalid
        let err = Cli::try_parse_from(argv).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("invalid value"), "parse error should mention invalid value: {msg}");
    }

    #[test]
    fn parse_translate_accepts_format_variants() {
        let argv = vec!["taco", "translate", "input.vtt", "--to", "en", "--format", "vtt"]; // valid variant
        let cli = Cli::try_parse_from(argv).expect("parse ok");
        match &cli.command {
            Commands::Translate(t) => {
                use crate::cli::SubtitleFormat::*;
                assert!(matches!(t.format, Vtt));
            }
            _ => panic!("expected translate"),
        }
    }

    #[test]
    fn init_writes_config_and_force_overwrites() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let tmp = unique_temp_dir("taco_cli_e2e_init");
        let cfg_path = tmp.join("taco.toml");

        // First write: no --force needed when file not exists
        let cfg_lossy1 = cfg_path.to_string_lossy().to_string();
        let argv1 = vec![
            "taco",
            "init",
            "--file", &cfg_lossy1,
            "--provider", "openai",
            "--model", "gpt-4o-mini",
            "--to", "zh",
        ];
        let cli1 = Cli::try_parse_from(argv1).expect("parse ok");
        match cli1.command {
            Commands::Init(args) => {
                handle_init_to(args, Vec::<u8>::new()).expect("first init should succeed");
            }
            _ => panic!("expected init"),
        }

        // Second write without --force should error
        let cfg_lossy2 = cfg_path.to_string_lossy().to_string();
        let argv2 = vec![
            "taco",
            "init",
            "--file", &cfg_lossy2,
            "--provider", "ollama",
            "--to", "ja",
        ];
        let cli2 = Cli::try_parse_from(argv2).expect("parse ok");
        match cli2.command {
            Commands::Init(args) => {
                let err = handle_init_to(args, Vec::<u8>::new()).unwrap_err();
                let msg = err.to_string();
                let chained: String = err.chain().map(|e| e.to_string()).collect::<Vec<_>>().join(" | ");
                assert!(msg.contains("already exists") || chained.contains("already exists"), "expected already exists error, got: {} | chain: {}", msg, chained);
            }
            _ => panic!("expected init"),
        }

        // Third write with --force should overwrite
        let cfg_lossy3 = cfg_path.to_string_lossy().to_string();
        let argv3 = vec![
            "taco",
            "init",
            "--file", &cfg_lossy3,
            "--provider", "ollama",
            "--to", "ja",
            "--force",
        ];
        let cli3 = Cli::try_parse_from(argv3).expect("parse ok");
        match cli3.command {
            Commands::Init(args) => {
                handle_init_to(args, Vec::<u8>::new()).expect("force init should succeed");
            }
            _ => panic!("expected init"),
        }

        let (cfg, _) = app_config::load(Some(&cfg_path)).expect("load cfg ok");
        let d = cfg.default.expect("default present");
        assert_eq!(d.provider.as_deref(), Some("ollama"));
        assert_eq!(d.to.as_deref(), Some("ja"));
    }

    #[test]
    fn init_stdout_prints_and_does_not_write() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let tmp = unique_temp_dir("taco_cli_e2e_init_stdout");
        let cfg_path = tmp.join("taco.toml");

        // With --stdout, nothing is written even if --file is provided
        let cfg_lossy = cfg_path.to_string_lossy().to_string();
        let argv = vec![
            "taco",
            "init",
            "--file", &cfg_lossy,
            "--provider", "openai",
            "--model", "gpt-4o-mini",
            "--to", "zh",
            "--stdout",
        ];
        let cli = Cli::try_parse_from(argv).expect("parse ok");
        match cli.command {
            Commands::Init(args) => {
                let mut buf = Vec::<u8>::new();
                handle_init_to(args, &mut buf).expect("init --stdout should succeed");
                let s = String::from_utf8(buf).unwrap();
                assert!(s.contains("[default]"));
                assert!(s.contains("provider = \"openai\""));
                assert!(s.contains("model = \"gpt-4o-mini\""));
                assert!(s.contains("to = \"zh\""));
                assert!(s.contains("from = \"auto\""));
                assert!(!cfg_path.exists(), "file should not be written when --stdout is used");
            }
            _ => panic!("expected init"),
        }
    }
}

fn handle_init_to(args: InitArgs, mut out: impl std::io::Write) -> Result<()> {
    if args.stdout {
        let buf = app_config::render_template(
            &args.provider,
            args.model.as_deref(),
            args.to.as_deref(),
            &args.from,
        );
        out.write_all(buf.as_bytes())?;
        return Ok(());
    }

    app_config::write_template(
        &args.file,
        &args.provider,
        args.model.as_deref(),
        args.to.as_deref(),
        &args.from,
        args.force,
    )
    .with_context(|| format!("writing config to {}", args.file.display()))?;

    writeln!(out,
        "Wrote config to {} (provider='{}', model={:?}, to={:?}, from={}, force={})",
        args.file.display(),
        args.provider,
        args.model,
        args.to,
        args.from,
        args.force
    )?;
    Ok(())
}

fn handle_init(args: InitArgs) -> Result<()> {
    let stdout = std::io::stdout();
    let handle = stdout.lock();
    handle_init_to(args, handle)
}
