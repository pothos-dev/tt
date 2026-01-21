use anyhow::{bail, Context, Result};
use chrono::{DateTime, Duration, Local, NaiveDate, Timelike};
use dialoguer::Confirm;
use std::collections::BTreeMap;
use std::process::Command;

use crate::model::{Block, PomodoroConfig, PomodoroPhase, PomodoroState, TaskData};
use crate::storage;
use crate::PomodoroAction;

pub fn start(task: &str) -> Result<()> {
    let mut data = storage::load()?;

    // Auto-stop any running task
    if let Some(active) = data.active_block_mut() {
        let task_name = active.task.clone();
        let duration = active.format_duration();
        active.end = Some(Local::now());
        println!("Stopped '{}' ({})", task_name, duration);
    }

    // Clear any paused task
    data.paused_task = None;

    let block = Block::new(task.to_string());
    println!("Started '{}' at {}", task, block.start.format("%H:%M"));
    data.blocks.push(block);

    storage::save(&data)?;
    Ok(())
}

pub fn stop(subtract_minutes: Option<i64>) -> Result<()> {
    let mut data = storage::load()?;

    if let Some(active) = data.active_block_mut() {
        let mut end_time = Local::now();
        if let Some(mins) = subtract_minutes {
            end_time = end_time - Duration::minutes(mins);
        }

        active.end = Some(end_time);

        let task_name = active.task.clone();
        let duration = active.format_duration();

        // Clear any paused task
        data.paused_task = None;

        println!("Stopped '{}' ({})", task_name, duration);
    } else if data.paused_task.is_some() {
        // No active task, but clear paused task
        let paused_name = data.paused_task.take().unwrap();
        println!("Cleared paused task '{}'", paused_name);
    } else {
        bail!("No active or paused task");
    }

    storage::save(&data)?;
    Ok(())
}

pub fn resume() -> Result<()> {
    let mut data = storage::load()?;

    if data.active_block().is_some() {
        bail!("A task is already running. Stop it first.");
    }

    let last_task = data
        .last_block()
        .ok_or_else(|| anyhow::anyhow!("No previous task to resume"))?
        .task
        .clone();

    let block = Block::new(last_task.clone());
    println!("Resumed '{}' at {}", last_task, block.start.format("%H:%M"));
    data.blocks.push(block);

    storage::save(&data)?;
    Ok(())
}

pub fn toggle_pause() -> Result<()> {
    let mut data = storage::load()?;

    if let Some(active) = data.active_block_mut() {
        // Task is active, pause it
        let task_name = active.task.clone();
        active.end = Some(Local::now());
        data.paused_task = Some(task_name.clone());

        // Switch pomodoro to pause phase if active
        if data.pomodoro.is_some() {
            data.pomodoro = Some(PomodoroState::new_pause());
            println!(
                "Paused '{}' (break: {}m)",
                task_name, data.pomodoro_config.pause_mins
            );
        } else {
            println!("Paused '{}'", task_name);
        }
    } else if let Some(paused) = data.paused_task.take() {
        // No active task, resume paused task
        let block = Block::new(paused.clone());

        // Switch pomodoro to work phase if active
        if data.pomodoro.is_some() {
            data.pomodoro = Some(PomodoroState::new_work());
            println!(
                "Resumed '{}' at {} (work: {}m)",
                paused,
                block.start.format("%H:%M"),
                data.pomodoro_config.work_mins
            );
        } else {
            println!("Resumed '{}' at {}", paused, block.start.format("%H:%M"));
        }
        data.blocks.push(block);
    } else {
        bail!("No active or paused task");
    }

    storage::save(&data)?;
    Ok(())
}

pub fn pause() -> Result<()> {
    let mut data = storage::load()?;

    if let Some(active) = data.active_block_mut() {
        let task_name = active.task.clone();
        active.end = Some(Local::now());
        data.paused_task = Some(task_name.clone());

        // Switch pomodoro to pause phase if active
        if data.pomodoro.is_some() {
            data.pomodoro = Some(PomodoroState::new_pause());
            println!(
                "Paused '{}' (break: {}m)",
                task_name, data.pomodoro_config.pause_mins
            );
        } else {
            println!("Paused '{}'", task_name);
        }

        storage::save(&data)?;
    }
    // Idempotent: do nothing if already paused or no active task

    Ok(())
}

pub fn list() -> Result<()> {
    let data = storage::load()?;

    if data.blocks.is_empty() {
        println!("No time blocks recorded.");
        return Ok(());
    }

    let mut blocks: Vec<_> = data.blocks.iter().collect();
    blocks.sort_by_key(|b| b.start);

    for block in blocks {
        let status = if block.is_active() { " (active)" } else { "" };
        let end_str = block
            .end
            .map(|e| e.format("%H:%M").to_string())
            .unwrap_or_else(|| "...".to_string());

        println!(
            "{} {} - {}  {}{}",
            block.start.format("%Y-%m-%d"),
            block.start.format("%H:%M"),
            end_str,
            block.task,
            status
        );
    }

    Ok(())
}

pub fn clear() -> Result<()> {
    let confirm = Confirm::new()
        .with_prompt("Delete all time blocks?")
        .default(false)
        .interact()?;

    if !confirm {
        println!("Aborted.");
        return Ok(());
    }

    let data = TaskData::default();
    storage::save(&data)?;
    println!("All blocks deleted.");
    Ok(())
}

pub fn current() -> Result<()> {
    let data = storage::load()?;

    let pomo_status = data
        .pomodoro
        .as_ref()
        .map(|p| p.format_status(&data.pomodoro_config));

    match data.active_block() {
        Some(block) => {
            let duration = block.format_duration();
            if let Some(pomo) = pomo_status {
                println!("{} [{} | {}]", block.task, duration, pomo);
            } else {
                println!("{} [{}]", block.task, duration);
            }
        }
        None => {
            if let Some(paused) = &data.paused_task {
                if let Some(pomo) = pomo_status {
                    println!("{} (paused) [{}]", paused, pomo);
                } else {
                    println!("{} (paused)", paused);
                }
            } else {
                if let Some(pomo) = pomo_status {
                    println!("No active task [{}]", pomo);
                } else {
                    println!("No active task.");
                }
            }
        }
    }

    Ok(())
}

pub fn rename(new_name: &str) -> Result<()> {
    let mut data = storage::load()?;

    // Find the index of the block to rename (active first, then last)
    let index = data
        .blocks
        .iter()
        .position(|b| b.is_active())
        .or_else(|| {
            if data.blocks.is_empty() {
                None
            } else {
                Some(data.blocks.len() - 1)
            }
        })
        .ok_or_else(|| anyhow::anyhow!("No task to rename"))?;

    let old_name = data.blocks[index].task.clone();
    data.blocks[index].task = new_name.to_string();

    println!("Renamed '{}' to '{}'", old_name, new_name);

    storage::save(&data)?;
    Ok(())
}

pub fn edit() -> Result<()> {
    let path = storage::get_data_path()?;

    if !path.exists() {
        storage::save(&TaskData::default())?;
    }

    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".to_string());

    let status = Command::new(&editor).arg(&path).status()?;

    if !status.success() {
        bail!("Editor exited with error");
    }

    Ok(())
}

/// Round a time to the nearest 30-minute slot boundary
fn round_to_slot(time: DateTime<Local>) -> DateTime<Local> {
    let minute = time.minute();
    let (hour_delta, new_minute) = if minute < 15 {
        (0, 0)
    } else if minute < 45 {
        (0, 30)
    } else {
        (1, 0)
    };

    time.with_minute(new_minute)
        .unwrap()
        .with_second(0)
        .unwrap()
        .with_nanosecond(0)
        .unwrap()
        + Duration::hours(hour_delta)
}

/// Get the slot start time for a given time (floor to 30-min boundary)
fn floor_to_slot(time: DateTime<Local>) -> DateTime<Local> {
    let minute = time.minute();
    let new_minute = if minute < 30 { 0 } else { 30 };

    time.with_minute(new_minute)
        .unwrap()
        .with_second(0)
        .unwrap()
        .with_nanosecond(0)
        .unwrap()
}

/// Format duration in minutes to a short string like "1h 30m" or "45m"
fn format_duration_short(mins: i64) -> String {
    let hours = mins / 60;
    let minutes = mins % 60;
    if hours > 0 {
        format!("{}h {}m", hours, minutes)
    } else {
        format!("{}m", minutes)
    }
}

/// Task entry for a slot with duration in that slot
struct SlotEntry {
    task: String,
    duration_mins: i64,
    /// Total duration of the original block (for display on first slot)
    total_duration_mins: i64,
    /// Whether this is the first slot for this block
    is_first_slot: bool,
}

pub fn shift(minutes: i64) -> Result<()> {
    let mut data = storage::load()?;

    // Find the active block index
    let active_idx = data
        .blocks
        .iter()
        .position(|b| b.is_active())
        .ok_or_else(|| anyhow::anyhow!("No active task to shift"))?;

    let active_block = &data.blocks[active_idx];
    let new_start = active_block.start - Duration::minutes(minutes);

    // Check for collision with any other block
    for (idx, block) in data.blocks.iter().enumerate() {
        if idx == active_idx {
            continue;
        }

        if let Some(end) = block.end {
            // Check if new start would be before this block's end
            if new_start < end && active_block.start >= end {
                bail!(
                    "Cannot shift: would collide with '{}' (ends at {})",
                    block.task,
                    end.format("%H:%M")
                );
            }
        }
    }

    let task_name = data.blocks[active_idx].task.clone();
    data.blocks[active_idx].start = new_start;

    println!(
        "Shifted '{}' back {} minutes (now starts at {})",
        task_name,
        minutes,
        new_start.format("%H:%M")
    );

    storage::save(&data)?;
    Ok(())
}

pub fn table() -> Result<()> {
    let data = storage::load()?;

    if data.blocks.is_empty() {
        println!("No time blocks recorded.");
        return Ok(());
    }

    // Group blocks by date
    let mut blocks_by_date: BTreeMap<NaiveDate, Vec<&Block>> = BTreeMap::new();
    for block in &data.blocks {
        let date = block.start.date_naive();
        blocks_by_date.entry(date).or_default().push(block);
    }

    for (date, blocks) in &blocks_by_date {
        // Build a map of slot -> entries
        let mut slot_map: BTreeMap<DateTime<Local>, Vec<SlotEntry>> = BTreeMap::new();

        for block in blocks {
            let end = block.end.unwrap_or_else(Local::now);

            // Round start to nearest slot
            let start_slot = round_to_slot(block.start);
            // For end, we need to check the 10-min extension rule
            let end_slot = {
                let floored = floor_to_slot(end);
                let mins_into_slot = (end - floored).num_minutes();
                if mins_into_slot >= 10 {
                    // Extend to include this slot
                    floored
                } else if floored > floor_to_slot(block.start) {
                    // Don't include this slot, go back to previous
                    floored - Duration::minutes(30)
                } else {
                    // Same slot as start
                    floored
                }
            };

            // Ensure start_slot <= end_slot
            let (start_slot, end_slot) = if start_slot > end_slot {
                (end_slot, start_slot)
            } else {
                (start_slot, end_slot)
            };

            // Calculate total duration for the entire block
            let total_duration_mins = (end - block.start).num_minutes();

            // Add entry to all slots this block spans
            let mut current_slot = start_slot;
            let mut is_first = true;
            while current_slot <= end_slot {
                // Calculate duration in this specific slot
                let slot_end = current_slot + Duration::minutes(30);
                let overlap_start = block.start.max(current_slot);
                let overlap_end = end.min(slot_end);
                let slot_duration = (overlap_end - overlap_start).num_minutes().max(0);

                slot_map.entry(current_slot).or_default().push(SlotEntry {
                    task: block.task.clone(),
                    duration_mins: slot_duration,
                    total_duration_mins,
                    is_first_slot: is_first,
                });

                is_first = false;
                current_slot = current_slot + Duration::minutes(30);
            }
        }

        if slot_map.is_empty() {
            continue;
        }

        // Get range of slots to display (first to last)
        let first_slot = *slot_map.keys().next().unwrap();
        let last_slot = *slot_map.keys().last().unwrap();

        // Print date header
        println!("{}", date.format("%A, %Y-%m-%d"));
        println!("{}", "─".repeat(40));

        // Iterate through all slots in range
        let mut current_slot = first_slot;
        while current_slot <= last_slot {
            let entries = slot_map.get(&current_slot);

            if let Some(entries) = entries {
                // Calculate total duration in this slot
                let total_duration: i64 = entries.iter().map(|e| e.duration_mins).sum();

                // Filter entries based on rules
                let filtered_entries: Vec<&SlotEntry> = entries
                    .iter()
                    .filter(|e| {
                        // Show if duration >= 10 mins, or if total slot duration > 15 mins
                        e.duration_mins >= 10 || total_duration > 15
                    })
                    .collect();

                if filtered_entries.is_empty() {
                    // Empty slot (all entries filtered out)
                    println!("{} │", current_slot.format("%H:%M"));
                } else {
                    // Check if all entries are continuations (not first slots)
                    let all_continuations = filtered_entries.iter().all(|e| !e.is_first_slot);

                    if all_continuations {
                        // Show dots for continuation
                        println!("{} │ :", current_slot.format("%H:%M"));
                    } else {
                        // Print first entry with time
                        let mut first_printed = false;
                        for entry in &filtered_entries {
                            if entry.is_first_slot {
                                // Format duration nicely
                                let duration_str = format_duration_short(entry.total_duration_mins);
                                if !first_printed {
                                    println!(
                                        "{} │ {} ({})",
                                        current_slot.format("%H:%M"),
                                        entry.task,
                                        duration_str
                                    );
                                    first_printed = true;
                                } else {
                                    println!("      │ {} ({})", entry.task, duration_str);
                                }
                            }
                            // Skip continuation entries in mixed slots
                        }
                        // If we only had continuations but filtered them, show the time
                        if !first_printed {
                            println!("{} │ :", current_slot.format("%H:%M"));
                        }
                    }
                }
            } else {
                // Empty slot
                println!("{} │", current_slot.format("%H:%M"));
            }

            current_slot = current_slot + Duration::minutes(30);
        }

        println!();
    }

    Ok(())
}

pub fn pomodoro(action: Option<PomodoroAction>) -> Result<()> {
    let mut data = storage::load()?;

    match action {
        None => {
            // Toggle pomodoro mode on/off
            if data.pomodoro.is_some() {
                data.pomodoro = None;
                println!("Pomodoro mode disabled");
            } else {
                data.pomodoro = Some(PomodoroState::new_work());
                println!(
                    "Pomodoro mode enabled ({}m work / {}m break)",
                    data.pomodoro_config.work_mins, data.pomodoro_config.pause_mins
                );
            }
        }
        Some(PomodoroAction::Toggle) => {
            if let Some(ref mut pomo) = data.pomodoro {
                match pomo.phase {
                    PomodoroPhase::Work => {
                        *pomo = PomodoroState::new_pause();
                        println!("Switched to break ({}m)", data.pomodoro_config.pause_mins);
                    }
                    PomodoroPhase::Pause => {
                        *pomo = PomodoroState::new_work();
                        println!("Switched to work ({}m)", data.pomodoro_config.work_mins);
                    }
                }
            } else {
                bail!("Pomodoro mode is not active. Run 'tt pomodoro' to enable it.");
            }
        }
        Some(PomodoroAction::Work) => {
            if let Some(ref mut pomo) = data.pomodoro {
                *pomo = PomodoroState::new_work();
                println!("Switched to work ({}m)", data.pomodoro_config.work_mins);
            } else {
                // Enable pomodoro mode and start work
                data.pomodoro = Some(PomodoroState::new_work());
                println!(
                    "Pomodoro mode enabled, starting work ({}m)",
                    data.pomodoro_config.work_mins
                );
            }
        }
        Some(PomodoroAction::Pause) => {
            if let Some(ref mut pomo) = data.pomodoro {
                *pomo = PomodoroState::new_pause();
                println!("Switched to break ({}m)", data.pomodoro_config.pause_mins);
            } else {
                // Enable pomodoro mode and start pause
                data.pomodoro = Some(PomodoroState::new_pause());
                println!(
                    "Pomodoro mode enabled, starting break ({}m)",
                    data.pomodoro_config.pause_mins
                );
            }
        }
        Some(PomodoroAction::Config { work_mins, pause_mins }) => {
            data.pomodoro_config = PomodoroConfig {
                work_mins,
                pause_mins,
            };
            println!("Pomodoro config updated: {}m work / {}m break", work_mins, pause_mins);
        }
        Some(PomodoroAction::Status) => {
            if let Some(ref pomo) = data.pomodoro {
                let status = pomo.format_status(&data.pomodoro_config);
                println!("Pomodoro: {}", status);
            } else {
                println!("Pomodoro mode is not active");
            }
            return Ok(()); // Don't save, just status check
        }
    }

    storage::save(&data)?;
    Ok(())
}

fn send_notification(title: &str, body: &str) {
    // Use notify-send (freedesktop standard, works with mako and other daemons)
    let _ = Command::new("notify-send")
        .arg("--urgency=critical")
        .arg("--app-name=tt")
        .arg(title)
        .arg(body)
        .spawn();
}

fn play_bell() {
    // Try freedesktop sound first, fall back to terminal bell
    let sound_paths = [
        "/usr/share/sounds/freedesktop/stereo/complete.oga",
        "/usr/share/sounds/freedesktop/stereo/bell.oga",
        "/usr/share/sounds/freedesktop/stereo/alarm-clock-elapsed.oga",
    ];

    for path in &sound_paths {
        if std::path::Path::new(path).exists() {
            // Try paplay (PulseAudio/PipeWire)
            if Command::new("paplay").arg(path).spawn().is_ok() {
                return;
            }
            // Try pw-play (PipeWire)
            if Command::new("pw-play").arg(path).spawn().is_ok() {
                return;
            }
        }
    }

    // Fallback: terminal bell
    print!("\x07");
}

pub fn pomodoro_daemon() -> Result<()> {
    use std::thread;
    use std::time::Duration as StdDuration;

    loop {
        let data = storage::load()?;

        let pomo = match &data.pomodoro {
            Some(p) => p,
            None => return Ok(()), // Pomodoro disabled, exit daemon
        };

        let remaining = pomo.remaining(&data.pomodoro_config);
        let remaining_secs = remaining.num_seconds();

        if remaining_secs <= 0 {
            // Time's up! Notify and switch phase
            let (title, body, next_phase) = match pomo.phase {
                PomodoroPhase::Work => (
                    "Work session complete!",
                    format!("Time for a {}m break", data.pomodoro_config.pause_mins),
                    PomodoroState::new_pause(),
                ),
                PomodoroPhase::Pause => (
                    "Break is over!",
                    format!("Time to work for {}m", data.pomodoro_config.work_mins),
                    PomodoroState::new_work(),
                ),
            };

            send_notification(title, &body);
            play_bell();

            // Save the new phase
            let mut data = storage::load()?;
            data.pomodoro = Some(next_phase);
            storage::save(&data)?;
        } else {
            // Sleep until phase ends (check every 60s to catch manual changes)
            let sleep_secs = remaining_secs.min(60) as u64;
            thread::sleep(StdDuration::from_secs(sleep_secs));
        }
    }
}

pub fn config(key: Option<String>, value: Option<String>) -> Result<()> {
    let mut data = storage::load()?;

    match (key, value) {
        (None, None) => {
            // Show all config
            println!("pomodoro.work = {}", data.pomodoro_config.work_mins);
            println!("pomodoro.pause = {}", data.pomodoro_config.pause_mins);
        }
        (Some(key), None) => {
            // Show specific key
            match key.as_str() {
                "pomodoro.work" => println!("{}", data.pomodoro_config.work_mins),
                "pomodoro.pause" => println!("{}", data.pomodoro_config.pause_mins),
                _ => bail!("Unknown config key: {}", key),
            }
        }
        (Some(key), Some(value)) => {
            // Set config value
            match key.as_str() {
                "pomodoro.work" => {
                    let mins: i64 = value.parse().context("Invalid number for pomodoro.work")?;
                    data.pomodoro_config.work_mins = mins;
                    println!("pomodoro.work = {}", mins);
                }
                "pomodoro.pause" => {
                    let mins: i64 = value.parse().context("Invalid number for pomodoro.pause")?;
                    data.pomodoro_config.pause_mins = mins;
                    println!("pomodoro.pause = {}", mins);
                }
                _ => bail!("Unknown config key: {}", key),
            }
            storage::save(&data)?;
        }
        (None, Some(_)) => {
            bail!("Cannot set value without specifying a key");
        }
    }

    Ok(())
}
