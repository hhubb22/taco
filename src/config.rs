use std::{
    env,
    fs,
    io,
    path::{Path, PathBuf},
};

use anyhow::Result;

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Config {
    pub default: Option<DefaultSection>,
    pub providers: Option<Providers>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct DefaultSection {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub batch_size: Option<usize>,
    pub concurrency: Option<usize>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Providers {
    pub openai: Option<OpenAiConfig>,
    pub ollama: Option<OllamaConfig>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct OpenAiConfig {
    pub api_key: Option<String>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct OllamaConfig {
    pub host: Option<String>,
    pub model: Option<String>,
}

/// Render the configuration template as a string. Secrets are not included.
pub fn render_template(
    provider: &str,
    model: Option<&str>,
    to: Option<&str>,
    from: &str,
) -> String {
    let mut buf = String::new();
    buf.push_str("# taco.toml — subtitle translation config\n");
    buf.push_str("# Secrets are read from environment variables; see sections below.\n\n");

    buf.push_str("[default]\n");
    buf.push_str(&format!("provider = \"{}\"\n", provider));
    if let Some(m) = model {
        buf.push_str(&format!("model = \"{}\"\n", m));
    }
    if let Some(tgt) = to {
        buf.push_str(&format!("to = \"{}\"\n", tgt));
    }
    buf.push_str(&format!("from = \"{}\"\n", from));
    buf.push_str("# batch_size = 16\n");
    buf.push_str("# concurrency = 4\n\n");

    buf.push_str("[providers.openai]\n");
    buf.push_str("# api_key = \"$OPENAI_API_KEY\"\n\n");

    buf.push_str("[providers.ollama]\n");
    buf.push_str("# host = \"$OLLAMA_HOST\"  # e.g., http://localhost:11434\n");
    buf.push_str("# model = \"llama3\"\n");
    buf
}

/// Load configuration from an explicit path, or from `./taco.toml` if present.
/// Returns the loaded config and the source path if found.
pub fn load(path: Option<&Path>) -> Result<(Config, Option<PathBuf>)> {
    if let Some(path) = path {
        let text = fs::read_to_string(path)?;
        let mut cfg: Config = toml::from_str(&text)?;
        apply_env_overrides(&mut cfg);
        return Ok((cfg, Some(path.to_path_buf())));
    }

    let cwd = env::current_dir()?;
    let default_path = cwd.join("taco.toml");
    if default_path.exists() {
        let text = fs::read_to_string(&default_path)?;
        let mut cfg: Config = toml::from_str(&text)?;
        apply_env_overrides(&mut cfg);
        return Ok((cfg, Some(default_path)));
    }

    let mut cfg = Config::default();
    apply_env_overrides(&mut cfg);
    Ok((cfg, None))
}

/// Apply environment variable fallbacks for provider secrets and endpoints.
pub fn apply_env_overrides(cfg: &mut Config) {
    // OPENAI_API_KEY
    let env_openai = env::var("OPENAI_API_KEY").ok();
    if env_openai.is_some() {
        let providers = cfg.providers.get_or_insert_with(Providers::default);
        let openai = providers.openai.get_or_insert_with(OpenAiConfig::default);
        if openai.api_key.is_none() {
            openai.api_key = env_openai;
        }
    }

    // OLLAMA_HOST
    let env_ollama_host = env::var("OLLAMA_HOST").ok();
    if env_ollama_host.is_some() {
        let providers = cfg.providers.get_or_insert_with(Providers::default);
        let ollama = providers.ollama.get_or_insert_with(OllamaConfig::default);
        if ollama.host.is_none() {
            ollama.host = env_ollama_host;
        }
    }
}

/// Write a new configuration file to `path` using the provided defaults.
/// This function does not include secrets; users should set env vars.
pub fn write_template(
    path: &Path,
    provider: &str,
    model: Option<&str>,
    to: Option<&str>,
    from: &str,
    force: bool,
) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    if path.exists() && !force {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("Config file already exists at {}", path.display()),
        )
        .into());
    }

    let buf = render_template(provider, model, to, from);
    fs::write(path, buf)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{test_lock, set_env, remove_env, unique_temp_dir};

    #[test]
    fn load_none_without_file_returns_default() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cfg_test1");
        env::set_current_dir(&tmp).unwrap();

        // Ensure env vars do not interfere
        let prev_openai = env::var("OPENAI_API_KEY").ok();
        let prev_ollama = env::var("OLLAMA_HOST").ok();
        remove_env("OPENAI_API_KEY");
        remove_env("OLLAMA_HOST");

        let (cfg, path) = load(None).unwrap();
        assert!(path.is_none(), "no config file expected");
        assert!(cfg.default.is_none());
        assert!(cfg.providers.is_none());

        // restore env and cwd
        if let Some(v) = prev_openai { set_env("OPENAI_API_KEY", v); } else { remove_env("OPENAI_API_KEY"); }
        if let Some(v) = prev_ollama { set_env("OLLAMA_HOST", v); } else { remove_env("OLLAMA_HOST"); }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn load_uses_cwd_taco_toml_and_applies_env_for_missing() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cfg_test2");
        env::set_current_dir(&tmp).unwrap();

        let toml_text = r#"
[default]
provider = "ollama"
from = "en"
to = "zh"
batch_size = 8
concurrency = 2

[providers.ollama]
host = "http://localhost:11434"
"#;
        fs::write(tmp.join("taco.toml"), toml_text).unwrap();

        // Set OPENAI_API_KEY so it gets applied (since file has no openai api_key)
        let prev_openai = env::var("OPENAI_API_KEY").ok();
        set_env("OPENAI_API_KEY", "env-openai-key");
        let prev_ollama = env::var("OLLAMA_HOST").ok();
        remove_env("OLLAMA_HOST"); // file already sets host

        let (cfg, path) = load(None).unwrap();
        let got = path.unwrap().canonicalize().unwrap();
        let expect = tmp.join("taco.toml").canonicalize().unwrap();
        assert_eq!(got, expect);

        let d = cfg.default.unwrap();
        assert_eq!(d.provider.unwrap(), "ollama");
        assert_eq!(d.from.unwrap(), "en");
        assert_eq!(d.to.unwrap(), "zh");
        assert_eq!(d.batch_size.unwrap(), 8);
        assert_eq!(d.concurrency.unwrap(), 2);

        let providers = cfg.providers.unwrap();
        let ollama = providers.ollama.unwrap();
        assert_eq!(ollama.host.unwrap(), "http://localhost:11434");
        let openai = providers.openai.unwrap();
        assert_eq!(openai.api_key.unwrap(), "env-openai-key");

        // restore env and cwd
        if let Some(v) = prev_openai { set_env("OPENAI_API_KEY", v); } else { remove_env("OPENAI_API_KEY"); }
        if let Some(v) = prev_ollama { set_env("OLLAMA_HOST", v); } else { remove_env("OLLAMA_HOST"); }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn load_explicit_path_takes_precedence_and_applies_env() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cfg_test3");
        env::set_current_dir(&tmp).unwrap();

        // A taco.toml in cwd that should be ignored when explicit path is provided
        fs::write(
            tmp.join("taco.toml"),
            "[default]\nprovider = \"openai\"\n",
        )
        .unwrap();

        // Custom config file with distinct values
        let custom = tmp.join("custom.toml");
        let custom_text = r#"
[default]
provider = "ollama"
to = "ja"

[providers.ollama]
host = "http://localhost:11435"
"#;
        fs::write(&custom, custom_text).unwrap();

        // Env to be applied
        let prev_openai = env::var("OPENAI_API_KEY").ok();
        set_env("OPENAI_API_KEY", "env-key-2");

        let (cfg, path) = load(Some(&custom)).unwrap();
        assert_eq!(path.unwrap().canonicalize().unwrap(), custom.canonicalize().unwrap());

        let d = cfg.default.unwrap();
        assert_eq!(d.provider.unwrap(), "ollama");
        assert_eq!(d.to.unwrap(), "ja");

        let providers = cfg.providers.unwrap();
        assert_eq!(providers.ollama.unwrap().host.unwrap(), "http://localhost:11435");
        assert_eq!(providers.openai.unwrap().api_key.unwrap(), "env-key-2");

        // restore env and cwd
        if let Some(v) = prev_openai { set_env("OPENAI_API_KEY", v); } else { remove_env("OPENAI_API_KEY"); }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn env_fallback_does_not_override_existing_values() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cfg_test4");
        env::set_current_dir(&tmp).unwrap();

        let toml_text = r#"
[providers.openai]
api_key = "from_file"

[providers.ollama]
host = "from_file"
"#;
        fs::write(tmp.join("taco.toml"), toml_text).unwrap();

        let prev_openai = env::var("OPENAI_API_KEY").ok();
        let prev_ollama = env::var("OLLAMA_HOST").ok();
        set_env("OPENAI_API_KEY", "from_env");
        set_env("OLLAMA_HOST", "from_env");

        let (cfg, _) = load(None).unwrap();
        let providers = cfg.providers.unwrap();
        assert_eq!(providers.openai.unwrap().api_key.unwrap(), "from_file");
        assert_eq!(providers.ollama.unwrap().host.unwrap(), "from_file");

        // restore env and cwd
        if let Some(v) = prev_openai { set_env("OPENAI_API_KEY", v); } else { remove_env("OPENAI_API_KEY"); }
        if let Some(v) = prev_ollama { set_env("OLLAMA_HOST", v); } else { remove_env("OLLAMA_HOST"); }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn load_explicit_path_missing_file_errors() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let tmp = unique_temp_dir("taco_cfg_test5");
        let missing = tmp.join("does_not_exist.toml");
        let res = load(Some(&missing));
        assert!(res.is_err(), "expected error when explicit config path is missing");
    }

    #[test]
    fn write_template_creates_file_and_parses() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let tmp = unique_temp_dir("taco_cfg_test6");
        let cfg_path = tmp.join("conf").join("taco.toml");

        write_template(
            &cfg_path,
            "openai",
            Some("gpt-4o-mini"),
            Some("zh"),
            "auto",
            false,
        )
        .unwrap();

        assert!(cfg_path.exists());

        let (cfg, src) = load(Some(&cfg_path)).unwrap();
        assert_eq!(src.unwrap().canonicalize().unwrap(), cfg_path.canonicalize().unwrap());

        let d = cfg.default.unwrap();
        assert_eq!(d.provider.unwrap(), "openai");
        assert_eq!(d.model.unwrap(), "gpt-4o-mini");
        assert_eq!(d.to.unwrap(), "zh");
        assert_eq!(d.from.unwrap(), "auto");
        assert!(d.batch_size.is_none());
        assert!(d.concurrency.is_none());

        // No secrets written by default template
        if let Some(providers) = cfg.providers {
            if let Some(openai) = providers.openai {
                assert!(openai.api_key.is_none());
            }
        }
    }

    #[test]
    fn write_template_existing_file_errors() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let tmp = unique_temp_dir("taco_cfg_test7");
        let cfg_path = tmp.join("taco.toml");
        fs::write(&cfg_path, "[default]\n").unwrap();
        let err = write_template(&cfg_path, "openai", None, None, "auto", false).unwrap_err();
        let msg = format!("{}", err);
        assert!(msg.contains("already exists"));
    }

    #[test]
    fn write_template_force_overwrites_existing() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());
        let tmp = unique_temp_dir("taco_cfg_test7_force");
        let cfg_path = tmp.join("taco.toml");

        // initial write
        write_template(&cfg_path, "openai", Some("gpt"), Some("zh"), "auto", false).unwrap();
        // force overwrite with different values
        write_template(&cfg_path, "ollama", Some("qwen"), Some("ja"), "en", true).unwrap();

        let (cfg, _) = load(Some(&cfg_path)).unwrap();
        let d = cfg.default.unwrap();
        assert_eq!(d.provider.unwrap(), "ollama");
        assert_eq!(d.model.unwrap(), "qwen");
        assert_eq!(d.to.unwrap(), "ja");
        assert_eq!(d.from.unwrap(), "en");
    }

    #[test]
    fn load_does_not_search_parents() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let old_cwd = env::current_dir().unwrap();
        let base = unique_temp_dir("taco_cfg_test8");
        let child = base.join("child");
        fs::create_dir_all(&child).unwrap();

        // Put taco.toml in parent only
        fs::write(base.join("taco.toml"), "[default]\nprovider=\"openai\"\n").unwrap();

        env::set_current_dir(&child).unwrap();
        let (cfg, src) = load(None).unwrap();
        assert!(src.is_none(), "should not load from parent directory");
        assert!(cfg.default.is_none());

        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn env_ollama_host_only_creates_section() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cfg_test9");
        env::set_current_dir(&tmp).unwrap();

        // No file
        let prev_openai = env::var("OPENAI_API_KEY").ok();
        let prev_ollama = env::var("OLLAMA_HOST").ok();
        remove_env("OPENAI_API_KEY");
        set_env("OLLAMA_HOST", "http://local:11434");

        let (cfg, src) = load(None).unwrap();
        assert!(src.is_none());
        let providers = cfg.providers.unwrap();
        assert!(providers.openai.is_none(), "openai should remain None");
        assert_eq!(providers.ollama.unwrap().host.unwrap(), "http://local:11434");

        // restore
        if let Some(v) = prev_openai { set_env("OPENAI_API_KEY", v); } else { remove_env("OPENAI_API_KEY"); }
        if let Some(v) = prev_ollama { set_env("OLLAMA_HOST", v); } else { remove_env("OLLAMA_HOST"); }
        env::set_current_dir(old_cwd).unwrap();
    }

    #[test]
    fn load_invalid_toml_errors() {
        let _g = test_lock().lock().unwrap_or_else(|e| e.into_inner());

        let old_cwd = env::current_dir().unwrap();
        let tmp = unique_temp_dir("taco_cfg_test10");
        env::set_current_dir(&tmp).unwrap();

        fs::write(tmp.join("taco.toml"), "this = [invalid").unwrap();
        let res = load(None);
        assert!(res.is_err(), "invalid TOML should error");

        env::set_current_dir(old_cwd).unwrap();
    }
}
