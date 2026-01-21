# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Install

```bash
cargo build --release && cp target/release/tt ~/.local/bin
```

Run this after making changes to test the installed binary.

## Architecture

`tt` is a CLI time tracker written in Rust using clap for argument parsing. Data is stored as YAML in `~/.config/tt/tasks.yml`.

**Module structure:**
- `main.rs` - CLI definition with clap derive macros, routes subcommands to handlers
- `commands.rs` - All command implementations (start, stop, resume, list, table, etc.)
- `model.rs` - Data structures: `Block` (single time entry) and `TaskData` (collection of blocks + pause state)
- `storage.rs` - YAML file I/O using serde_yaml

**Key concepts:**
- A `Block` has a task name, start time, and optional end time (None = currently active)
- Only one block can be active at a time; starting a new task auto-stops the current one
- `paused_task` field tracks task name when using toggle-pause, allowing resume without a completed block
- The `table` command displays time in 30-minute slots with rounding logic for visual overview
