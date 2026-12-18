use crate::layout::Action::{self, *};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

pub const SHORTCUTS: [(&str, &str, &str, Action); 18] = [
    ("MoveToCenter", "Center", "alt+cmd+c", Center),
    ("MoveToFullscreen", "Maximize", "alt+cmd+f", Maximize),
    ("MoveToLeftHalf", "Left Half", "alt+cmd+left", Left),
    ("MoveToRightHalf", "Right Half", "alt+cmd+right", Right),
    ("MoveToTopHalf", "Top Half", "alt+cmd+up", Top),
    ("MoveToBottomHalf", "Bottom Half", "alt+cmd+down", Bottom),
    ("MoveToUpperLeft", "Upper Left", "ctrl+cmd+left", UpperLeft),
    (
        "MoveToLowerLeft",
        "Lower Left",
        "ctrl+shift+cmd+left",
        LowerLeft,
    ),
    (
        "MoveToUpperRight",
        "Upper Right",
        "ctrl+cmd+right",
        UpperRight,
    ),
    (
        "MoveToLowerRight",
        "Lower Right",
        "ctrl+shift+cmd+right",
        LowerRight,
    ),
    (
        "MoveToNextDisplay",
        "Next Display",
        "ctrl+alt+cmd+right",
        NextDisplay,
    ),
    (
        "MoveToPreviousDisplay",
        "Previous Display",
        "ctrl+alt+cmd+left",
        PreviousDisplay,
    ),
    ("MoveToNextThird", "Next Third", "ctrl+alt+right", NextThird),
    (
        "MoveToPreviousThird",
        "Previous Third",
        "ctrl+alt+left",
        PreviousThird,
    ),
    ("MakeLarger", "Make Larger", "ctrl+alt+shift+right", Larger),
    (
        "MakeSmaller",
        "Make Smaller",
        "ctrl+alt+shift+left",
        Smaller,
    ),
    ("UndoLastMove", "Undo", "alt+cmd+z", Undo),
    ("RedoLastMove", "Redo", "alt+shift+cmd+z", Redo),
];

#[derive(Serialize, Deserialize)]
struct Shortcut<'a> {
    shortcut_name: std::borrow::Cow<'a, str>,
    shortcut_key_binding: Option<std::borrow::Cow<'a, str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub key: u32,
    pub modifiers: u32,
}

pub fn path() -> Option<PathBuf> {
    std::env::home_dir()
        .map(|home| home.join("Library/Application Support/Spectacle/Shortcuts.json"))
}

pub fn create_defaults(path: &Path) -> Result<(), String> {
    let defaults: Vec<_> = SHORTCUTS
        .iter()
        .map(|(name, _, binding, _)| Shortcut {
            shortcut_name: (*name).into(),
            shortcut_key_binding: Some((*binding).into()),
        })
        .collect();
    let mut bytes = serde_json::to_vec_pretty(&defaults).map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    let result = (|| {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => return Ok(()),
            Err(error) => return Err(error),
        };
        file.write_all(&bytes)
    })();
    result.map_err(|error| error.to_string())
}

pub fn defaults() -> [Option<Binding>; SHORTCUTS.len()] {
    SHORTCUTS.map(|(_, _, binding, _)| parse(binding))
}

pub fn load(path: &Path) -> Result<[Option<Binding>; SHORTCUTS.len()], String> {
    let json = match fs::read(path) {
        Ok(json) => json,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(defaults()),
        Err(error) => return Err(error.to_string()),
    };
    parse_config(&json)
}

fn parse_config(json: &[u8]) -> Result<[Option<Binding>; SHORTCUTS.len()], String> {
    let shortcuts: Vec<Shortcut<'_>> =
        serde_json::from_slice(json).map_err(|error| error.to_string())?;
    let mut bindings = defaults();
    for shortcut in shortcuts {
        if let Some(index) = SHORTCUTS
            .iter()
            .position(|(name, ..)| *name == shortcut.shortcut_name)
        {
            bindings[index] = match shortcut.shortcut_key_binding {
                Some(binding) => Some(parse(&binding).ok_or_else(|| {
                    format!("Invalid shortcut for {}: {binding}", shortcut.shortcut_name)
                })?),
                None => None,
            };
        }
    }
    for (index, binding) in bindings.iter().enumerate() {
        if binding.is_some() && bindings[..index].contains(binding) {
            return Err(format!("Duplicate shortcut for {}", SHORTCUTS[index].0));
        }
    }
    Ok(bindings)
}

fn parse(binding: &str) -> Option<Binding> {
    let binding = binding.to_ascii_lowercase();
    let mut parts = binding.rsplit('+').map(str::trim);
    let name = parts.next()?;
    let key = key_code(name)?;
    let mut modifiers = 0;
    for modifier in parts {
        modifiers |= match modifier {
            "cmd" | "command" => 1 << 8,
            "shift" => 1 << 9,
            "alt" | "option" => 1 << 11,
            "ctrl" | "control" => 1 << 12,
            _ => return None,
        };
    }
    let function_key = name
        .strip_prefix('f')
        .and_then(|number| number.parse::<u8>().ok())
        .is_some_and(|number| (1..=20).contains(&number));
    (modifiers != 0 || function_key).then_some(Binding { key, modifiers })
}

// The ANSI and named virtual key codes from HIToolbox's Events.h.
fn key_code(key: &str) -> Option<u32> {
    Some(match key {
        "0" => 29,
        "1" => 18,
        "2" => 19,
        "3" => 20,
        "4" => 21,
        "5" => 23,
        "6" => 22,
        "7" => 26,
        "8" => 28,
        "9" => 25,
        "a" => 0,
        "b" => 11,
        "c" => 8,
        "d" => 2,
        "e" => 14,
        "f" => 3,
        "g" => 5,
        "h" => 4,
        "i" => 34,
        "j" => 38,
        "k" => 40,
        "l" => 37,
        "m" => 46,
        "n" => 45,
        "o" => 31,
        "p" => 35,
        "q" => 12,
        "r" => 15,
        "s" => 1,
        "t" => 17,
        "u" => 32,
        "v" => 9,
        "w" => 13,
        "x" => 7,
        "y" => 16,
        "z" => 6,
        "=" => 24,
        "-" => 27,
        "]" => 30,
        "[" => 33,
        "'" => 39,
        ";" => 41,
        "\\" => 42,
        "," => 43,
        "/" => 44,
        "." => 47,
        "`" => 50,
        "f1" => 122,
        "f2" => 120,
        "f3" => 99,
        "f4" => 118,
        "f5" => 96,
        "f6" => 97,
        "f7" => 98,
        "f8" => 100,
        "f9" => 101,
        "f10" => 109,
        "f11" => 103,
        "f12" => 111,
        "f13" => 105,
        "f14" => 107,
        "f15" => 113,
        "f16" => 106,
        "f17" => 64,
        "f18" => 79,
        "f19" => 80,
        "f20" => 90,
        "keypaddecimal" => 65,
        "keypadmultiply" => 67,
        "keypadplus" => 69,
        "keypadclear" => 71,
        "keypaddivide" => 75,
        "keypadenter" => 76,
        "keypadminus" => 78,
        "keypadequals" => 81,
        "keypad0" => 82,
        "keypad1" => 83,
        "keypad2" => 84,
        "keypad3" => 85,
        "keypad4" => 86,
        "keypad5" => 87,
        "keypad6" => 88,
        "keypad7" => 89,
        "keypad8" => 91,
        "keypad9" => 92,
        "return" => 36,
        "tab" => 48,
        "space" => 49,
        "delete" => 51,
        "escape" => 53,
        "command" => 55,
        "shift" => 56,
        "capslock" => 57,
        "option" => 58,
        "control" => 59,
        "rightshift" => 60,
        "rightoption" => 61,
        "rightcontrol" => 62,
        "function" => 63,
        "volumeup" => 72,
        "volumedown" => 73,
        "mute" => 74,
        "help" => 114,
        "home" => 115,
        "pageup" => 116,
        "forwarddelete" => 117,
        "end" => 119,
        "pagedown" => 121,
        "left" => 123,
        "right" => 124,
        "down" => 125,
        "up" => 126,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_legacy_bindings_and_keeps_defaults_for_missing_actions() {
        let bindings = parse_config(
            br#"[
            {"shortcut_name":"MoveToCenter","shortcut_key_binding":"COMMAND+Shift+F12"},
            {"shortcut_name":"MoveToFullscreen","shortcut_key_binding":null},
            {"shortcut_name":"MoveToRightHalf","shortcut_key_binding":"f20"}
        ]"#,
        )
        .unwrap();
        assert_eq!(
            bindings[0],
            Some(Binding {
                key: 111,
                modifiers: 768
            })
        );
        assert_eq!(bindings[1], None);
        assert_eq!(bindings[2], parse("alt+cmd+left"));
        assert_eq!(
            bindings[3],
            Some(Binding {
                key: 90,
                modifiers: 0
            })
        );
    }

    #[test]
    fn rejects_duplicate_shortcuts() {
        let result = parse_config(
            br#"[
            {"shortcut_name":"MoveToCenter","shortcut_key_binding":"alt+cmd+f"}
        ]"#,
        );
        assert!(result.is_err());
    }
}
