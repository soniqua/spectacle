mod layout;
mod macos;
mod shortcuts;

use layout::{Action, Rect};
use macos::{Application, Hotkey, Window};
use shortcuts::{Binding, SHORTCUTS};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::c_void;

const EDIT_SHORTCUTS: usize = SHORTCUTS.len();
const RELOAD_SHORTCUTS: usize = EDIT_SHORTCUTS + 1;
const ACCESSIBILITY: usize = RELOAD_SHORTCUTS + 1;
const QUIT: usize = ACCESSIBILITY + 1;

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

struct Change {
    window: Window,
    before: Rect,
    after: Rect,
}

#[derive(Default)]
struct History {
    undo: Vec<Change>,
    redo: Vec<Change>,
}

impl History {
    fn record(&mut self, change: Change) {
        self.redo.clear();
        if self.undo.len() == 50 {
            self.undo.remove(0);
        }
        self.undo.push(change);
    }

    fn restore(&mut self, redo: bool) -> Option<()> {
        let (source, destination) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        while let Some(change) = source.pop() {
            let Some(current) = change.window.frame() else {
                continue;
            };
            let target = if redo { change.after } else { change.before };
            let actual = change.window.move_to(current, target, None);
            if actual.is_some_and(|actual| actual == target || actual != current) {
                destination.push(change);
                return Some(());
            }
            source.push(change);
            return None;
        }
        None
    }
}

#[derive(Default)]
struct State {
    hotkeys: Vec<Hotkey>,
    history: HashMap<i32, History>,
    requested_access: HashSet<Option<String>>,
}

impl State {
    fn register(&mut self, bindings: [Option<Binding>; SHORTCUTS.len()]) -> Vec<String> {
        self.hotkeys.clear();
        let mut errors = Vec::new();
        for (index, binding) in bindings.into_iter().enumerate() {
            if let Some(Binding { key, modifiers }) = binding {
                match Hotkey::register(index, key, modifiers) {
                    Ok(hotkey) => self.hotkeys.push(hotkey),
                    Err(status) => {
                        errors.push(format!("{} (macOS error {status})", SHORTCUTS[index].1))
                    }
                }
            }
        }
        errors
    }

    fn apply(&mut self, action: Action) -> Option<()> {
        let app = Application::frontmost()?;
        let bundle_id = app.bundle_id.as_deref();
        let prompt = !self.requested_access.contains(&app.bundle_id);
        if !macos::accessibility_for(bundle_id, prompt) {
            self.requested_access.insert(app.bundle_id);
            return None;
        }
        self.requested_access.remove(&app.bundle_id);
        let history = self.history.entry(app.pid).or_default();
        if matches!(action, Action::Undo | Action::Redo) {
            return history.restore(action == Action::Redo);
        }

        let window = app.window()?;
        let before = window.frame()?;
        let screens = macos::screens();
        // Prefer the primary display on ties, including windows entirely off screen.
        let mut source = 0;
        let mut largest_overlap = 0.0;
        for (index, screen) in screens.iter().enumerate() {
            let overlap = before.overlap(screen.frame);
            if overlap > largest_overlap {
                source = index;
                largest_overlap = overlap;
            }
        }
        let index = match action {
            Action::NextDisplay if screens.len() > 1 => (source + 1) % screens.len(),
            Action::PreviousDisplay if screens.len() > 1 => {
                (source + screens.len() - 1) % screens.len()
            }
            Action::NextDisplay | Action::PreviousDisplay => return None,
            _ => source,
        };
        let bounds = screens.get(index)?.visible;
        let target = action.destination(before, bounds);
        if target != before {
            let after = window.move_to(before, target, Some(bounds))?;
            if after != before {
                history.record(Change {
                    window,
                    before,
                    after,
                });
                return Some(());
            }
        }
        None
    }
}

fn apply(index: usize) {
    if let Some((_, _, _, action)) = SHORTCUTS.get(index) {
        let result = STATE.with(|state| state.try_borrow_mut().ok()?.apply(*action));
        if result.is_none() {
            unsafe { macos::NSBeep() };
        }
    }
}

unsafe extern "C" fn hotkey_handler(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    if let Some(index) = unsafe { macos::hotkey_id(event) } {
        apply(index);
        0
    } else {
        macos::EVENT_NOT_HANDLED
    }
}

unsafe extern "C" fn menu_handler(_: *mut c_void, _: *mut c_void, sender: *mut c_void) {
    match unsafe { macos::menu_tag(sender) } {
        EDIT_SHORTCUTS => {
            let result = shortcuts::path()
                .ok_or_else(|| "Could not find your home directory.".to_string())
                .and_then(|path| {
                    shortcuts::create_defaults(&path)?;
                    macos::open_file(&path.to_string_lossy())
                        .then_some(())
                        .ok_or_else(|| format!("Could not open {}.", path.display()))
                });
            if let Err(error) = result {
                macos::alert(&error);
            }
        }
        RELOAD_SHORTCUTS => match load_shortcuts() {
            Ok(bindings) => register(bindings),
            Err(error) => macos::alert(&error),
        },
        ACCESSIBILITY => macos::open_window_control_settings(),
        QUIT => macos::quit(),
        index => apply(index),
    }
}

fn load_shortcuts() -> Result<[Option<Binding>; SHORTCUTS.len()], String> {
    match shortcuts::path() {
        Some(path) => shortcuts::load(&path)
            .map_err(|error| format!("Could not load {}\n{error}", path.display())),
        None => Ok(shortcuts::defaults()),
    }
}

fn register(bindings: [Option<Binding>; SHORTCUTS.len()]) {
    let errors = STATE.with(|state| state.borrow_mut().register(bindings));
    if !errors.is_empty() {
        macos::alert(&format!(
            "macOS could not register these shortcuts. You can change them from the menu.\n\n{}",
            errors.join("\n"),
        ));
    }
}

fn main() {
    let mut menu: Vec<_> = SHORTCUTS
        .iter()
        .enumerate()
        .map(|(index, (_, title, _, _))| (index, *title))
        .collect();
    menu.extend([
        (0, ""),
        (EDIT_SHORTCUTS, "Edit Shortcuts…"),
        (RELOAD_SHORTCUTS, "Reload Shortcuts"),
        (ACCESSIBILITY, "Window Control Permissions…"),
        (0, ""),
        (QUIT, "Quit Spectacle"),
    ]);
    macos::run(&menu, menu_handler, || {
        macos::accessibility_for(None, true);
        match macos::install_hotkey_handler(hotkey_handler) {
            Ok(()) => match load_shortcuts() {
                Ok(bindings) => register(bindings),
                Err(error) => {
                    macos::alert(&format!("{error}\nUsing the default shortcuts."));
                    register(shortcuts::defaults());
                }
            },
            Err(status) => macos::alert(&format!(
                "Could not initialize global shortcuts (macOS error {status})."
            )),
        }
    });
}
