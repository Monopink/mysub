/// Settings module for subconverter-rs
///
/// This module handles loading and processing of configuration settings.
///
/// Example of template variable usage:
///
/// ```rust
/// use mysub::{update_settings_from_content, Settings};
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() {
/// let ini_content = r#"
/// [template]
/// template_path=./templates
/// clash_dns_port=5353
/// "#;
///
/// // Update settings
/// update_settings_from_content(ini_content).await.unwrap();
///
/// // Access template variables
/// let settings = Settings::current();
/// assert_eq!(settings.template_path, "./templates");
/// assert_eq!(settings.template_vars.get("clash_dns_port"), Some(&"5353".to_string()));
/// # }
/// ```
///
/// Template variables can be accessed from settings.template_vars HashMap
pub mod conversions;
pub mod ini_settings;
pub mod settings_struct;
pub mod toml_settings;
pub mod yaml_settings;

// Re-export settings types
pub use ini_settings::IniSettings;
pub use settings_struct::*;
pub use toml_settings::TomlSettings;
pub use yaml_settings::YamlSettings;
