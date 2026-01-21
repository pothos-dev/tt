mod commands;
mod model;
mod storage;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "tt")]
#[command(about = "A simple CLI time tracker")]
struct Cli {
    /// Run pomodoro daemon (silent, notify on phase end)
    #[arg(long)]
    daemon: bool,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Start tracking a task
    Start {
        /// Name of the task
        #[arg(trailing_var_arg = true, num_args = 1..)]
        task: Vec<String>,
    },

    /// Stop the current task
    Stop {
        /// Minutes to subtract from end time
        minutes: Option<i64>,
    },

    /// Resume the last task
    Resume,

    /// List all time blocks
    List,

    /// Delete all time blocks
    Clear,

    /// Show the current task
    Current,

    /// Toggle pause: pause active task or resume paused task
    TogglePause,

    /// Pause the current task (idempotent, for external tools)
    Pause,

    /// Rename the current or last task
    Rename {
        /// New name for the task
        #[arg(trailing_var_arg = true, num_args = 1..)]
        new_name: Vec<String>,
    },

    /// Open the data file in your editor
    Edit,

    /// Show time blocks in a tabular view with 30-minute slots
    Table,

    /// Shift the current block's start time back by X minutes
    Shift {
        /// Minutes to shift back
        minutes: i64,
    },

    /// Pomodoro mode commands
    Pomodoro {
        #[command(subcommand)]
        action: Option<PomodoroAction>,
    },

    /// Show or set configuration values
    Config {
        /// Config key (e.g., pomodoro.work, pomodoro.pause)
        key: Option<String>,
        /// Value to set
        value: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum PomodoroAction {
    /// Toggle between work and pause phases
    Toggle,
    /// Switch to work phase
    Work,
    /// Switch to pause/break phase
    Pause,
    /// Configure pomodoro timings
    Config {
        /// Work duration in minutes
        work_mins: i64,
        /// Pause/break duration in minutes
        pause_mins: i64,
    },
    /// Show current pomodoro status
    Status,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.daemon {
        return commands::pomodoro_daemon();
    }

    match cli.command {
        Some(Commands::Start { task }) => commands::start(&task.join(" ")),
        Some(Commands::Stop { minutes }) => commands::stop(minutes),
        Some(Commands::Resume) => commands::resume(),
        Some(Commands::List) => commands::list(),
        Some(Commands::Clear) => commands::clear(),
        Some(Commands::Current) => commands::current(),
        Some(Commands::TogglePause) => commands::toggle_pause(),
        Some(Commands::Pause) => commands::pause(),
        Some(Commands::Rename { new_name }) => commands::rename(&new_name.join(" ")),
        Some(Commands::Edit) => commands::edit(),
        Some(Commands::Table) => commands::table(),
        Some(Commands::Shift { minutes }) => commands::shift(minutes),
        Some(Commands::Pomodoro { action }) => commands::pomodoro(action),
        Some(Commands::Config { key, value }) => commands::config(key, value),
        None => commands::current(), // Default: show current task
    }
}
