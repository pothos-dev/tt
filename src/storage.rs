use anyhow::{Context, Result};
use std::fs;
use std::path::PathBuf;

use crate::model::TaskData;

pub fn get_data_path() -> Result<PathBuf> {
    let config_dir = dirs::config_dir().context("Could not find config directory")?;
    let tt_dir = config_dir.join("tt");
    Ok(tt_dir.join("tasks.yml"))
}

pub fn load() -> Result<TaskData> {
    let path = get_data_path()?;

    if !path.exists() {
        return Ok(TaskData::default());
    }

    let contents = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read {}", path.display()))?;

    let data: TaskData = serde_yaml::from_str(&contents)
        .with_context(|| format!("Failed to parse {}", path.display()))?;

    Ok(data)
}

pub fn save(data: &TaskData) -> Result<()> {
    let path = get_data_path()?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create directory {}", parent.display()))?;
    }

    let contents = serde_yaml::to_string(data).context("Failed to serialize data")?;

    fs::write(&path, contents)
        .with_context(|| format!("Failed to write {}", path.display()))?;

    Ok(())
}
