use crate::commands::color as c;
use clap::Args;
use sanctifier_core::{CustomRule, SanctifyConfig};
use std::fs;
use std::path::{Path, PathBuf};
use tracing::{error, warn};

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum TelemetrySetting {
    On,
    Off,
}

impl TelemetrySetting {
    fn as_bool(self) -> bool {
        matches!(self, Self::On)
    }
}

#[derive(Args, Debug)]
pub struct InitArgs {
    /// Path to the target directory where .sanctify.toml should be written
    #[arg(default_value = ".")]
    pub path: PathBuf,

    /// Force overwrite existing configuration file
    #[arg(short, long)]
    pub force: bool,

    /// Opt into minimal anonymous telemetry collection
    #[arg(long, value_enum)]
    pub telemetry: Option<TelemetrySetting>,
}

pub struct ConfigGenerator;

impl ConfigGenerator {
    pub fn generate_default_config() -> SanctifyConfig {
        SanctifyConfig {
            ignore_paths: vec!["target".to_string(), ".git".to_string()],
            enabled_rules: vec![
                "auth_gaps".to_string(),
                "panics".to_string(),
                "arithmetic".to_string(),
                "ledger_size".to_string(),
            ],
            ledger_limit: 64000,
            telemetry: false,
            strict_mode: false,
            rules: vec![
                CustomRule {
                    name: "no_unsafe_block".to_string(),
                    pattern: "unsafe\\s*\\{".to_string(),
                    description: String::new(),
                    severity: sanctifier_core::RuleSeverity::Critical,
                },
                CustomRule {
                    name: "no_mem_forget".to_string(),
                    pattern: "std::mem::forget".to_string(),
                    description: String::new(),
                    severity: sanctifier_core::RuleSeverity::High,
                },
            ],
            approaching_threshold: 0.8,
            smt_timeout_ms: None,
        }
    }
}

pub struct FileWriter;

impl FileWriter {
    pub fn config_exists(path: &Path) -> bool {
        path.join(".sanctify.toml").exists()
    }

    pub fn write_config(config: &SanctifyConfig, path: &Path) -> anyhow::Result<PathBuf> {
        let config_path = path.join(".sanctify.toml");
        let toml_string = toml::to_string_pretty(config)?;
        fs::write(&config_path, toml_string)?;
        Ok(config_path)
    }
}

pub struct OutputFormatter;

impl OutputFormatter {
    pub fn display_success(config_path: &Path) {
        println!("{} Configuration file created successfully!", c::green("✓"));
        println!("   Location: {}", config_path.display());
    }

    pub fn display_existing_file_warning() {
        warn!(
            target: "sanctifier",
            "Configuration file already exists: .sanctify.toml. Use --force to overwrite the existing configuration"
        );
    }

    pub fn display_error(error: &anyhow::Error) {
        error!(target: "sanctifier", error = %error, "Failed to create configuration file");
    }
}

fn set_telemetry(dir: &Path, enabled: bool) -> anyhow::Result<PathBuf> {
    let config_path = dir.join(".sanctify.toml");
    let mut document: toml_edit::DocumentMut = fs::read_to_string(&config_path)?.parse()?;
    document["telemetry"] = toml_edit::value(enabled);
    fs::write(&config_path, document.to_string())?;
    Ok(config_path)
}

pub fn exec(args: InitArgs, path: Option<PathBuf>) -> anyhow::Result<()> {
    use std::env;

    // Get target directory. Prefer an explicit override, then the positional
    // `path` argument (which defaults to "."), falling back to the current dir.
    let target_dir = match path {
        Some(p) => p,
        None if args.path.as_os_str().is_empty() => env::current_dir()?,
        None => args.path.clone(),
    };

    // Ensure directory exists
    if !target_dir.exists() {
        fs::create_dir_all(&target_dir)?;
    }

    // Changing the telemetry choice keeps the rest of an existing config.
    if let (Some(telemetry), true, false) = (
        args.telemetry,
        FileWriter::config_exists(&target_dir),
        args.force,
    ) {
        let config_path = set_telemetry(&target_dir, telemetry.as_bool())?;
        println!(
            "{} Telemetry is now {} in {}",
            c::green("✓"),
            if telemetry.as_bool() { "on" } else { "off" },
            config_path.display()
        );
        return Ok(());
    }

    // Check for existing config file
    if FileWriter::config_exists(&target_dir) && !args.force {
        OutputFormatter::display_existing_file_warning();
        anyhow::bail!("configuration file already exists");
    }

    // Generate default configuration
    let mut config = ConfigGenerator::generate_default_config();
    if let Some(telemetry) = args.telemetry {
        config.telemetry = telemetry.as_bool();
    }

    // Write configuration to file
    match FileWriter::write_config(&config, &target_dir) {
        Ok(config_path) => {
            // Create a minimal Soroban project scaffold
            let cargo_path = target_dir.join("Cargo.toml");
            if !cargo_path.exists() {
                fs::write(
                    &cargo_path,
                    format!(
                        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
                        target_dir
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("sanctifier-project")
                    ),
                )?;
            }

            let src_dir = target_dir.join("src");
            if !src_dir.exists() {
                fs::create_dir_all(&src_dir)?;
            }
            let lib_rs_path = src_dir.join("lib.rs");
            if !lib_rs_path.exists() {
                fs::write(&lib_rs_path, "// Generated by sanctifier init\n")?;
            }

            let gitignore_path = target_dir.join(".gitignore");
            if gitignore_path.exists() {
                if let Ok(content) = fs::read_to_string(&gitignore_path) {
                    if !content.contains(".sanctifier_cache.json") {
                        let mut new_content = content;
                        if !new_content.ends_with('\n') {
                            new_content.push('\n');
                        }
                        new_content.push_str(".sanctifier_cache.json\n");
                        let _ = fs::write(&gitignore_path, new_content);
                    }
                }
            } else {
                let _ = fs::write(&gitignore_path, "target/\n.sanctifier_cache.json\n");
            }

            OutputFormatter::display_success(&config_path);
            Ok(())
        }
        Err(e) => {
            OutputFormatter::display_error(&e);
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::test_support::CWD_LOCK;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn test_generate_default_config() {
        let config = ConfigGenerator::generate_default_config();

        // Verify ignore_paths
        assert_eq!(config.ignore_paths, vec!["target", ".git"]);

        // Verify enabled_rules
        assert_eq!(
            config.enabled_rules,
            vec!["auth_gaps", "panics", "arithmetic", "ledger_size"]
        );

        // Verify ledger_limit
        assert_eq!(config.ledger_limit, 64000);

        // Verify strict_mode
        assert!(!config.strict_mode);

        // Verify approaching_threshold
        assert_eq!(config.approaching_threshold, 0.8);

        // Verify custom_rules
        assert_eq!(config.rules.len(), 2);

        let rule1 = &config.rules[0];
        assert_eq!(rule1.name, "no_unsafe_block");
        assert_eq!(rule1.pattern, "unsafe\\s*\\{");

        let rule2 = &config.rules[1];
        assert_eq!(rule2.name, "no_mem_forget");
        assert_eq!(rule2.pattern, "std::mem::forget");
    }

    #[test]
    fn test_config_has_all_required_fields() {
        let config = ConfigGenerator::generate_default_config();

        // Ensure all required fields are present and non-empty where appropriate
        assert!(
            !config.ignore_paths.is_empty(),
            "ignore_paths should not be empty"
        );
        assert!(
            !config.enabled_rules.is_empty(),
            "enabled_rules should not be empty"
        );
        assert!(config.ledger_limit > 0, "ledger_limit should be positive");
        assert!(
            config.approaching_threshold > 0.0 && config.approaching_threshold < 1.0,
            "approaching_threshold should be between 0 and 1"
        );
    }

    #[test]
    fn test_custom_rules_have_valid_patterns() {
        let config = ConfigGenerator::generate_default_config();

        for rule in &config.rules {
            assert!(
                !rule.name.is_empty(),
                "Custom rule name should not be empty"
            );
            assert!(
                !rule.pattern.is_empty(),
                "Custom rule pattern should not be empty"
            );

            // Verify patterns are valid regex
            let regex_result = regex::Regex::new(&rule.pattern);
            assert!(
                regex_result.is_ok(),
                "Pattern '{}' should be a valid regex",
                rule.pattern
            );
        }
    }

    #[test]
    fn test_config_exists_returns_false_when_no_file() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path();

        assert!(!FileWriter::config_exists(path));
    }

    #[test]
    fn test_config_exists_returns_true_when_file_exists() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path();
        let config_path = path.join(".sanctify.toml");

        // Create the file
        fs::write(&config_path, "test content").unwrap();

        assert!(FileWriter::config_exists(path));
    }

    #[test]
    fn test_write_config_creates_file() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path();
        let config = ConfigGenerator::generate_default_config();

        let result = FileWriter::write_config(&config, path);

        assert!(result.is_ok());
        let config_path = result.unwrap();
        assert!(config_path.exists());
        assert_eq!(config_path.file_name().unwrap(), ".sanctify.toml");
    }

    #[test]
    fn test_write_config_creates_valid_toml() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path();
        let config = ConfigGenerator::generate_default_config();

        let result = FileWriter::write_config(&config, path);
        assert!(result.is_ok());

        let config_path = result.unwrap();
        let content = fs::read_to_string(&config_path).unwrap();

        // Verify it's valid TOML by parsing it
        let parsed: Result<SanctifyConfig, _> = toml::from_str(&content);
        assert!(parsed.is_ok(), "Generated TOML should be parseable");
    }

    #[test]
    fn test_write_config_returns_correct_path() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path();
        let config = ConfigGenerator::generate_default_config();

        let result = FileWriter::write_config(&config, path);
        assert!(result.is_ok());

        let returned_path = result.unwrap();
        let expected_path = path.join(".sanctify.toml");
        assert_eq!(returned_path, expected_path);
    }

    #[test]
    fn test_exec_creates_config_in_temp_dir() {
        let temp_dir = TempDir::new().unwrap();
        let args = InitArgs {
            path: temp_dir.path().to_path_buf(),
            force: false,
            telemetry: None,
        };

        // Execute init command
        let result = exec(args, Some(temp_dir.path().to_path_buf()));

        // Verify success
        assert!(result.is_ok(), "exec should succeed in empty directory");

        // Verify file was created
        let config_path = temp_dir.path().join(".sanctify.toml");
        assert!(config_path.exists(), "Config file should be created");

        // Verify content is valid TOML
        let content = fs::read_to_string(&config_path).unwrap();
        let parsed: Result<SanctifyConfig, _> = toml::from_str(&content);
        assert!(parsed.is_ok(), "Generated TOML should be parseable");
    }

    #[test]
    fn test_exec_with_existing_file_without_force() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join(".sanctify.toml");

        // Create existing file
        fs::write(&config_path, "existing content").unwrap();

        let args = InitArgs {
            path: temp_dir.path().to_path_buf(),
            force: false,
            telemetry: None,
        };

        // Change to temp directory
        let _guard = CWD_LOCK.lock().unwrap();
        let original_dir = std::env::current_dir().unwrap();
        std::env::set_current_dir(temp_dir.path()).unwrap();

        // Execute init command
        let result = exec(args, Some(temp_dir.path().to_path_buf()));

        // Restore original directory
        std::env::set_current_dir(original_dir).unwrap();

        // Verify command failed and file was not modified
        assert!(result.is_err(), "exec should fail without --force");
        let content = fs::read_to_string(&config_path).unwrap();
        assert_eq!(content, "existing content", "File should not be modified");
    }

    #[test]
    fn test_telemetry_choice_updates_existing_config_in_place() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join(".sanctify.toml");
        fs::write(
            &config_path,
            "# keep me\nledger_limit = 123\n\n[[rules]]\nname = \"r\"\npattern = \"x\"\n",
        )
        .unwrap();

        for (setting, expected) in [(TelemetrySetting::On, true), (TelemetrySetting::Off, false)] {
            let args = InitArgs {
                path: temp_dir.path().to_path_buf(),
                force: false,
                telemetry: Some(setting),
            };
            exec(args, None).unwrap();

            let content = fs::read_to_string(&config_path).unwrap();
            let config: SanctifyConfig = toml::from_str(&content).unwrap();
            assert_eq!(config.telemetry, expected);
            assert_eq!(config.ledger_limit, 123);
            assert_eq!(config.rules.len(), 1);
            assert!(content.starts_with("# keep me"));
        }
        assert!(!temp_dir.path().join("Cargo.toml").exists());
    }

    #[test]
    fn test_exec_with_force_overwrites_existing_file() {
        let temp_dir = TempDir::new().unwrap();
        let config_path = temp_dir.path().join(".sanctify.toml");

        // Create existing file
        fs::write(&config_path, "existing content").unwrap();

        let args = InitArgs {
            path: temp_dir.path().to_path_buf(),
            force: true,
            telemetry: None,
        };

        // Execute init command
        let result = exec(args, Some(temp_dir.path().to_path_buf()));

        // Verify success
        assert!(result.is_ok(), "exec should succeed with force flag");

        // Verify file was overwritten
        let content = fs::read_to_string(&config_path).unwrap();
        assert_ne!(content, "existing content", "File should be overwritten");
        assert!(
            content.contains("ignore_paths"),
            "Should contain default config"
        );
    }
}
