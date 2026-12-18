# Spectacle

Spectacle is a Rust menu bar app for macOS 27.3. Use global keyboard shortcuts to tile, resize, or move the focused window between displays.

## Build and run

Install Rust and the macOS Command Line Tools, then run:

```sh
./packaging/build-app.sh
open build/Spectacle.app
```

The build script uses Cargo to compile for your Mac’s architecture and ad hoc signs the app for local use.

## Grant window control

Choose **Window Control Permissions…** from the Spectacle menu to open **System Settings → Privacy & Security → System & App Protection Override**.

1. Select Spectacle under **Recently Requested**, or use **Choose App…** to select `build/Spectacle.app`.
2. Allow Spectacle to control the apps whose windows you want to move.
3. Open a Finder window and press ⌥⌘← to check that it moves to the left half of the screen.

If macOS asks for permission again after a local rebuild, grant it to the rebuilt app.

## Default shortcuts

⌃ is Control, ⌥ is Option, ⇧ is Shift, and ⌘ is Command.

| Window action | Shortcut |
| --- | --- |
| Center | ⌥⌘C |
| Maximize | ⌥⌘F |
| Left or right half | ⌥⌘← / ⌥⌘→ |
| Top or bottom half | ⌥⌘↑ / ⌥⌘↓ |
| Upper left or upper right | ⌃⌘← / ⌃⌘→ |
| Lower left or lower right | ⌃⇧⌘← / ⌃⇧⌘→ |
| Previous or next third | ⌃⌥← / ⌃⌥→ |
| Previous or next display | ⌃⌥⌘← / ⌃⌥⌘→ |
| Make smaller or larger | ⌃⌥⇧← / ⌃⌥⇧→ |
| Undo or redo | ⌥⌘Z / ⌥⇧⌘Z |

Repeat a half or corner shortcut to cycle through half, two-thirds, and one-third sizes. The thirds shortcuts cycle through columns and rows. Some apps limit how small their windows can become.

## Customize shortcuts

Choose **Edit Shortcuts…** from the Spectacle menu to open `~/Library/Application Support/Spectacle/Shortcuts.json`. Change a `shortcut_key_binding` to a combination such as `ctrl+alt+left` or set it to `null` to disable it. Save the file, then choose **Reload Shortcuts**.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

## License

[MIT](LICENSE.md). Spectacle was originally created by Eric Czarny.
