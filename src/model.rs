use chrono::{DateTime, Duration, Local};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

mod datetime_minute {
    use super::*;
    use chrono::NaiveDateTime;

    const FORMAT: &str = "%Y-%m-%dT%H:%M";
    const FORMAT_WITH_TZ: &str = "%Y-%m-%dT%H:%M%:z";

    pub fn serialize<S>(date: &DateTime<Local>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let s = date.format(FORMAT).to_string();
        serializer.serialize_str(&s)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<DateTime<Local>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        // Try naive format first (no timezone)
        if let Ok(naive) = NaiveDateTime::parse_from_str(&s, FORMAT) {
            return Ok(naive.and_local_timezone(Local).unwrap());
        }
        // Try minute-resolution with timezone
        if let Ok(dt) = DateTime::parse_from_str(&s, FORMAT_WITH_TZ) {
            return Ok(dt.with_timezone(&Local));
        }
        // Fall back to RFC3339 for existing data with full precision
        DateTime::parse_from_rfc3339(&s)
            .map(|dt| dt.with_timezone(&Local))
            .map_err(serde::de::Error::custom)
    }
}

mod datetime_minute_option {
    use super::*;
    use chrono::NaiveDateTime;

    const FORMAT: &str = "%Y-%m-%dT%H:%M";
    const FORMAT_WITH_TZ: &str = "%Y-%m-%dT%H:%M%:z";

    pub fn serialize<S>(date: &Option<DateTime<Local>>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match date {
            Some(d) => {
                let s = d.format(FORMAT).to_string();
                serializer.serialize_some(&s)
            }
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<DateTime<Local>>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let opt: Option<String> = Option::deserialize(deserializer)?;
        match opt {
            Some(s) => {
                // Try naive format first (no timezone)
                if let Ok(naive) = NaiveDateTime::parse_from_str(&s, FORMAT) {
                    return Ok(Some(naive.and_local_timezone(Local).unwrap()));
                }
                // Try minute-resolution with timezone
                if let Ok(dt) = DateTime::parse_from_str(&s, FORMAT_WITH_TZ) {
                    return Ok(Some(dt.with_timezone(&Local)));
                }
                // Fall back to RFC3339 for existing data with full precision
                DateTime::parse_from_rfc3339(&s)
                    .map(|dt| Some(dt.with_timezone(&Local)))
                    .map_err(serde::de::Error::custom)
            }
            None => Ok(None),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PomodoroPhase {
    Work,
    Pause,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PomodoroConfig {
    #[serde(default = "default_work_mins")]
    pub work_mins: i64,
    #[serde(default = "default_pause_mins")]
    pub pause_mins: i64,
}

fn default_work_mins() -> i64 {
    25
}

fn default_pause_mins() -> i64 {
    5
}

impl Default for PomodoroConfig {
    fn default() -> Self {
        Self {
            work_mins: default_work_mins(),
            pause_mins: default_pause_mins(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PomodoroState {
    pub phase: PomodoroPhase,
    #[serde(with = "datetime_minute")]
    pub phase_started: DateTime<Local>,
}

impl PomodoroState {
    pub fn new_work() -> Self {
        Self {
            phase: PomodoroPhase::Work,
            phase_started: Local::now(),
        }
    }

    pub fn new_pause() -> Self {
        Self {
            phase: PomodoroPhase::Pause,
            phase_started: Local::now(),
        }
    }

    pub fn phase_duration(&self) -> Duration {
        Local::now() - self.phase_started
    }

    pub fn remaining(&self, config: &PomodoroConfig) -> Duration {
        let total_mins = match self.phase {
            PomodoroPhase::Work => config.work_mins,
            PomodoroPhase::Pause => config.pause_mins,
        };
        let total = Duration::minutes(total_mins);
        let elapsed = self.phase_duration();
        if elapsed >= total {
            Duration::zero()
        } else {
            total - elapsed
        }
    }

    pub fn format_status(&self, config: &PomodoroConfig) -> String {
        let remaining = self.remaining(config);
        let mins = remaining.num_minutes();
        let phase_name = match self.phase {
            PomodoroPhase::Work => "work",
            PomodoroPhase::Pause => "break",
        };
        format!("{}m {}", mins, phase_name)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Block {
    pub task: String,
    #[serde(with = "datetime_minute")]
    pub start: DateTime<Local>,
    #[serde(default, skip_serializing_if = "Option::is_none", with = "datetime_minute_option")]
    pub end: Option<DateTime<Local>>,
}

impl Block {
    pub fn new(task: String) -> Self {
        Self {
            task,
            start: Local::now(),
            end: None,
        }
    }

    pub fn is_active(&self) -> bool {
        self.end.is_none()
    }

    pub fn duration(&self) -> chrono::Duration {
        let end = self.end.unwrap_or_else(Local::now);
        end - self.start
    }

    pub fn format_duration(&self) -> String {
        let dur = self.duration();
        let hours = dur.num_hours();
        let minutes = dur.num_minutes() % 60;
        if hours > 0 {
            format!("{}h {}m", hours, minutes)
        } else {
            format!("{}m", minutes)
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct TaskData {
    #[serde(default)]
    pub blocks: Vec<Block>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_task: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pomodoro: Option<PomodoroState>,
    #[serde(default)]
    pub pomodoro_config: PomodoroConfig,
}

impl TaskData {
    pub fn active_block(&self) -> Option<&Block> {
        self.blocks.iter().find(|b| b.is_active())
    }

    pub fn active_block_mut(&mut self) -> Option<&mut Block> {
        self.blocks.iter_mut().find(|b| b.is_active())
    }

    pub fn last_block(&self) -> Option<&Block> {
        self.blocks.last()
    }
}
