# tt

A simple CLI time tracker.

## Installation

```bash
cargo build --release && cp target/release/tt ~/.local/bin
```

## Usage

```bash
tt start <task>      # Start tracking a task (auto-stops any running task)
tt stop [minutes]    # Stop the current task (optionally subtract minutes)
tt resume            # Resume the last task
tt pause             # Pause the current task (idempotent)
tt toggle-pause      # Toggle pause state
tt current           # Show the current or paused task
tt list              # List all time blocks
tt table             # Show time blocks in 30-minute slot view
tt rename <name>     # Rename the current or last task
tt shift <minutes>   # Shift active task's start time back
tt edit              # Open data file in editor
tt clear             # Delete all time blocks
```

## Data Storage

Time blocks are stored in `~/.config/tt/tasks.yml`.

## Idle/Suspend Integration

The `pause` command is idempotent (safe to call multiple times) and designed for external tool integration. Configure your idle daemon to call `tt pause` when idle is detected.

### swayidle

Add to `~/.config/swayidle/config`:

```
timeout 300 'tt pause'
before-sleep 'tt pause'
```

Then start swayidle (e.g., in your compositor config).

### hypridle

Add to `~/.config/hypr/hypridle.conf`:

```
listener {
    timeout = 300
    on-timeout = tt pause
}
```

### systemd (suspend only)

If you only want to pause on suspend without an idle daemon, create `~/.config/systemd/user/tt-suspend.service`:

```ini
[Unit]
Description=Pause tt on suspend
Before=sleep.target

[Service]
Type=oneshot
ExecStart=%h/.local/bin/tt pause

[Install]
WantedBy=sleep.target
```

Enable with:

```bash
systemctl --user enable tt-suspend.service
```

### Resuming

After idle/suspend pauses tracking, manually resume with:

```bash
tt resume
```
