use std::path::PathBuf;

use anyhow::Result;
use khairn_inference::discover_installed_models;
use khairn_storage::KhairnPaths;

pub fn run(dir: Option<&str>) -> Result<()> {
    let models_dir = match dir {
        Some(raw) if !raw.trim().is_empty() => PathBuf::from(raw),
        _ => KhairnPaths::resolve()?.models_dir,
    };
    let models = discover_installed_models(&models_dir);
    let payload = serde_json::json!({
        "modelsDir": models_dir.to_string_lossy(),
        "models": models,
    });
    println!("{}", serde_json::to_string_pretty(&payload)?);
    Ok(())
}
