use crate::layout::Rect;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::null_mut;

type Id = *mut c_void;
type Selector = *mut c_void;

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Selector;
    fn objc_msgSend();
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
    fn objc_allocateClassPair(parent: Id, name: *const c_char, extra: usize) -> Id;
    fn objc_registerClassPair(class: Id);
    fn class_addMethod(
        class: Id,
        selector: Selector,
        method: MenuCallback,
        types: *const c_char,
    ) -> bool;
    fn objc_autoreleasePoolPush() -> Id;
    fn objc_autoreleasePoolPop(pool: Id);
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    pub fn NSBeep();
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Id);
    fn CFEqual(a: Id, b: Id) -> u8;
    fn CFGetTypeID(value: Id) -> usize;
    fn CFStringCreateWithCString(allocator: Id, string: *const c_char, encoding: u32) -> Id;
}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: Id;
    static kAXTrustedCheckOptionTargetBundleIdentifier: Id;
    static kAXTrustedCheckTargetAllApplications: Id;
    fn AXIsProcessTrustedWithOptions(options: Id) -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> Id;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementSetMessagingTimeout(element: Id, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(element: Id, attr: Id, value: *mut Id) -> i32;
    fn AXUIElementSetAttributeValue(element: Id, attr: Id, value: Id) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> Id;
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetValue(value: Id, kind: u32, output: *mut c_void) -> u8;
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> Id;
    fn GetEventDispatcherTarget() -> Id;
    fn InstallEventHandler(
        target: Id,
        handler: HotkeyCallback,
        count: usize,
        events: *const EventType,
        data: Id,
        output: *mut Id,
    ) -> i32;
    fn GetEventParameter(
        event: Id,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        output: Id,
    ) -> i32;
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: HotkeyId,
        target: Id,
        options: u32,
        output: *mut Id,
    ) -> i32;
    fn UnregisterEventHotKey(hotkey: Id) -> i32;
}

// Each call supplies the C ABI types of its AppKit selector.
macro_rules! msg {
    ($receiver:expr, $name:literal $(, $arg:expr => $ty:ty)* ; $ret:ty) => {{
        let send: unsafe extern "C" fn(Id, Selector $(, $ty)*) -> $ret =
            std::mem::transmute(objc_msgSend as *const ());
        send($receiver, sel_registerName($name.as_ptr()) $(, $arg)*)
    }};
}

fn class(name: &CStr) -> Id {
    unsafe { objc_getClass(name.as_ptr()) }
}

fn string(value: &str) -> Id {
    let value = CString::new(value.replace('\0', "")).expect("NUL removed");
    unsafe {
        msg!(class(c"NSString"), c"stringWithUTF8String:", value.as_ptr() => *const c_char; Id)
    }
}

fn workspace() -> Id {
    unsafe { msg!(class(c"NSWorkspace"), c"sharedWorkspace"; Id) }
}

struct Owned(Id);

impl Owned {
    fn new(value: Id) -> Option<Self> {
        if value.is_null() {
            None
        } else {
            Some(Self(value))
        }
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

fn cf_string(value: &CStr) -> Owned {
    Owned::new(unsafe { CFStringCreateWithCString(null_mut(), value.as_ptr(), 0x08000100) })
        .expect("could not allocate a Core Foundation string")
}

struct Pool(Id);

impl Pool {
    fn new() -> Self {
        Self(unsafe { objc_autoreleasePoolPush() })
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        unsafe { objc_autoreleasePoolPop(self.0) }
    }
}

pub fn accessibility_for(bundle_id: Option<&str>, prompt: bool) -> bool {
    unsafe {
        let target = bundle_id
            .map(string)
            .unwrap_or(kAXTrustedCheckTargetAllApplications);
        let options = msg!(class(c"NSMutableDictionary"), c"dictionary"; Id);
        msg!(options, c"setObject:forKey:", target => Id,
            kAXTrustedCheckOptionTargetBundleIdentifier => Id; ());
        if prompt {
            let yes = msg!(class(c"NSNumber"), c"numberWithBool:", true => bool; Id);
            msg!(options, c"setObject:forKey:", yes => Id, kAXTrustedCheckOptionPrompt => Id; ());
        }
        AXIsProcessTrustedWithOptions(options) != 0
    }
}

pub fn open_file(path: &str) -> bool {
    unsafe {
        let url = msg!(class(c"NSURL"), c"fileURLWithPath:", string(path) => Id; Id);
        msg!(workspace(), c"openURL:", url => Id; bool)
    }
}

pub fn open_window_control_settings() {
    unsafe {
        let path = string(
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility",
        );
        let url = msg!(class(c"NSURL"), c"URLWithString:", path => Id; Id);
        msg!(workspace(), c"openURL:", url => Id; bool);
    }
}

pub fn alert(message: &str) {
    unsafe {
        let alert = msg!(class(c"NSAlert"), c"new"; Id);
        msg!(alert, c"setMessageText:", string("Spectacle") => Id; ());
        msg!(alert, c"setInformativeText:", string(message) => Id; ());
        msg!(alert, c"runModal"; isize);
        msg!(alert, c"release"; ());
    }
}

pub struct Application {
    element: Owned,
    pub pid: i32,
    pub bundle_id: Option<String>,
}

impl Application {
    pub fn frontmost() -> Option<Self> {
        unsafe {
            let app = msg!(workspace(), c"frontmostApplication"; Id);
            let pid = msg!(app, c"processIdentifier"; i32);
            if pid <= 0 || pid as u32 == std::process::id() {
                return None;
            }
            let element = Owned::new(AXUIElementCreateApplication(pid))?;
            AXUIElementSetMessagingTimeout(element.0, 0.25);
            let identifier = msg!(app, c"bundleIdentifier"; Id);
            let identifier = msg!(identifier, c"UTF8String"; *const c_char);
            let bundle_id = (!identifier.is_null())
                .then(|| CStr::from_ptr(identifier).to_string_lossy().into_owned());
            Some(Self {
                element,
                pid,
                bundle_id,
            })
        }
    }

    pub fn window(&self) -> Option<Window> {
        let element = copy_attribute(&self.element, c"AXFocusedWindow")?;
        if unsafe { CFGetTypeID(element.0) != AXUIElementGetTypeID() } {
            return None;
        }
        let window = Window(element);
        if window.attribute_equals(c"AXRole", c"AXSheet")
            || window.attribute_equals(c"AXSubrole", c"AXSystemDialog")
        {
            return None;
        }
        Some(window)
    }
}

pub struct Window(Owned);

fn copy_attribute(element: &Owned, attr: &CStr) -> Option<Owned> {
    let mut value = null_mut();
    let status = unsafe { AXUIElementCopyAttributeValue(element.0, cf_string(attr).0, &mut value) };
    if status == 0 { Owned::new(value) } else { None }
}

impl Window {
    fn attribute_equals(&self, name: &CStr, expected: &CStr) -> bool {
        copy_attribute(&self.0, name)
            .is_some_and(|value| unsafe { CFEqual(value.0, cf_string(expected).0) != 0 })
    }

    pub fn frame(&self) -> Option<Rect> {
        let [x, y] = self.read_pair(c"AXPosition", 1)?;
        let [w, h] = self.read_pair(c"AXSize", 2)?;
        (w > 0.0 && h > 0.0).then_some(Rect { x, y, w, h })
    }

    fn read_pair(&self, attr: &CStr, kind: u32) -> Option<[f64; 2]> {
        let value = copy_attribute(&self.0, attr)?;
        let mut pair: [f64; 2] = [0.0; 2];
        let success = unsafe {
            CFGetTypeID(value.0) == AXValueGetTypeID()
                && AXValueGetValue(value.0, kind, pair.as_mut_ptr().cast()) != 0
        };
        (success && pair.iter().all(|v| v.is_finite())).then_some(pair)
    }

    fn write_pair(&self, attr: &CStr, kind: u32, pair: [f64; 2]) {
        unsafe {
            if let Some(value) = Owned::new(AXValueCreate(kind, pair.as_ptr().cast())) {
                AXUIElementSetAttributeValue(self.0.0, cf_string(attr).0, value.0);
            }
        }
    }

    fn set_frame(&self, rect: Rect, resize: bool) {
        // Set size again after moving across display boundaries.
        if resize {
            self.write_pair(c"AXSize", 2, [rect.w, rect.h]);
        }
        self.write_pair(c"AXPosition", 1, [rect.x, rect.y]);
        if resize {
            self.write_pair(c"AXSize", 2, [rect.w, rect.h]);
        }
    }

    pub fn move_to(&self, from: Rect, target: Rect, bounds: Option<Rect>) -> Option<Rect> {
        let resize = from.w != target.w || from.h != target.h;
        self.set_frame(target, resize);
        let mut actual = self.frame()?;
        let Some(bounds) = bounds else {
            return Some(actual);
        };

        // Terminal windows can round the requested size up to a whole cell.
        let mut requested = target;
        if resize {
            for _ in 0..12 {
                if actual.w <= target.w && actual.h <= target.h {
                    break;
                }
                if actual.w > target.w {
                    requested.w -= 2.0;
                }
                if actual.h > target.h {
                    requested.h -= 2.0;
                }
                if requested.w < target.w * 0.85 || requested.h < target.h * 0.85 {
                    break;
                }
                self.set_frame(requested, true);
                actual = self.frame()?;
            }
        }

        let adjusted = Rect {
            x: target.x + ((target.w - actual.w) / 2.0).floor(),
            y: target.y + ((target.h - actual.h) / 2.0).floor(),
            ..actual
        }
        .constrained_to(bounds);
        if adjusted != actual {
            self.set_frame(adjusted, false);
            actual = self.frame()?;
        }
        Some(actual)
    }
}

pub struct Screen {
    pub frame: Rect,
    pub visible: Rect,
}

fn screen_rect(screen: Id, selector: &CStr) -> Rect {
    unsafe {
        let selector = sel_registerName(selector.as_ptr());
        #[cfg(target_arch = "aarch64")]
        {
            let send: unsafe extern "C" fn(Id, Selector) -> Rect =
                std::mem::transmute(objc_msgSend as *const ());
            send(screen, selector)
        }
        #[cfg(target_arch = "x86_64")]
        {
            let send: unsafe extern "C" fn(*mut Rect, Id, Selector) =
                std::mem::transmute(objc_msgSend_stret as *const ());
            let mut result = Rect::default();
            send(&mut result, screen, selector);
            result
        }
    }
}

pub fn screens() -> Vec<Screen> {
    unsafe {
        let screens = msg!(class(c"NSScreen"), c"screens"; Id);
        let count = msg!(screens, c"count"; usize);
        let mut screens: Vec<_> = (0..count)
            .map(|index| {
                let screen = msg!(screens, c"objectAtIndex:", index => usize; Id);
                Screen {
                    frame: screen_rect(screen, c"frame"),
                    visible: screen_rect(screen, c"visibleFrame"),
                }
            })
            .collect();
        if let Some(primary) = screens.first() {
            let top = primary.frame.bottom();
            for screen in &mut screens {
                screen.frame.y = top - screen.frame.bottom();
                screen.visible.y = top - screen.visible.bottom();
            }
            // Keep the primary first, then preserve Spectacle's right-to-left display order.
            screens[1..].sort_by(|a, b| {
                b.frame
                    .x
                    .total_cmp(&a.frame.x)
                    .then_with(|| a.frame.y.total_cmp(&b.frame.y))
            });
        }
        screens
    }
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Default)]
struct HotkeyId {
    signature: u32,
    id: u32,
}

const HOTKEY_SIGNATURE: u32 = u32::from_be_bytes(*b"Spct");
pub const EVENT_NOT_HANDLED: i32 = -9874;
pub type HotkeyCallback = unsafe extern "C" fn(Id, Id, Id) -> i32;

pub fn install_hotkey_handler(handler: HotkeyCallback) -> Result<(), i32> {
    let event = EventType {
        class: u32::from_be_bytes(*b"keyb"),
        kind: 5,
    };
    let status = unsafe {
        InstallEventHandler(
            GetApplicationEventTarget(),
            handler,
            1,
            &event,
            null_mut(),
            null_mut(),
        )
    };
    if status == 0 { Ok(()) } else { Err(status) }
}

/// The caller must supply the live Carbon event passed to its handler.
pub unsafe fn hotkey_id(event: Id) -> Option<usize> {
    let mut id = HotkeyId::default();
    let status = unsafe {
        GetEventParameter(
            event,
            u32::from_be_bytes(*b"----"),
            u32::from_be_bytes(*b"hkid"),
            null_mut(),
            size_of::<HotkeyId>(),
            null_mut(),
            (&mut id as *mut HotkeyId).cast(),
        )
    };
    (status == 0 && id.signature == HOTKEY_SIGNATURE).then_some(id.id as usize)
}

pub struct Hotkey(Id);

impl Hotkey {
    pub fn register(index: usize, key: u32, modifiers: u32) -> Result<Self, i32> {
        let mut reference = null_mut();
        let id = HotkeyId {
            signature: HOTKEY_SIGNATURE,
            id: index as u32,
        };
        let status = unsafe {
            RegisterEventHotKey(
                key,
                modifiers,
                id,
                GetEventDispatcherTarget(),
                1,
                &mut reference,
            )
        };
        if status == 0 {
            Ok(Self(reference))
        } else {
            Err(status)
        }
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        unsafe { UnregisterEventHotKey(self.0) };
    }
}

type MenuCallback = unsafe extern "C" fn(Id, Selector, Id);

/// The sender must be the live NSMenuItem passed to the menu callback.
pub unsafe fn menu_tag(sender: Id) -> usize {
    unsafe { msg!(sender, c"tag"; usize) }
}

pub fn quit() {
    unsafe {
        let app = msg!(class(c"NSApplication"), c"sharedApplication"; Id);
        msg!(app, c"terminate:", null_mut() => Id; ());
    }
}

pub fn run(entries: &[(usize, &str)], callback: MenuCallback, ready: impl FnOnce()) {
    let _pool = Pool::new();
    unsafe {
        let app = msg!(class(c"NSApplication"), c"sharedApplication"; Id);
        msg!(app, c"setActivationPolicy:", 1isize => isize; bool);

        let target_class =
            objc_allocateClassPair(class(c"NSObject"), c"SpectacleMenuTarget".as_ptr(), 0);
        let selector = sel_registerName(c"spectacleAction:".as_ptr());
        assert!(
            !target_class.is_null()
                && class_addMethod(target_class, selector, callback, c"v@:@".as_ptr())
        );
        objc_registerClassPair(target_class);
        let target = msg!(target_class, c"new"; Id);

        let bar = msg!(class(c"NSStatusBar"), c"systemStatusBar"; Id);
        let status = msg!(bar, c"statusItemWithLength:", -1.0f64 => f64; Id);
        let status = msg!(status, c"retain"; Id);
        let button = msg!(status, c"button"; Id);
        let image = msg!(class(c"NSImage"), c"imageNamed:", string("StatusItem") => Id; Id);
        if image.is_null() {
            msg!(button, c"setTitle:", string("Spectacle") => Id; ());
        } else {
            msg!(image, c"setTemplate:", true => bool; ());
            msg!(button, c"setImage:", image => Id; ());
        }
        msg!(button, c"setToolTip:", string("Spectacle") => Id; ());

        let menu = msg!(class(c"NSMenu"), c"new"; Id);
        msg!(menu, c"setAutoenablesItems:", false => bool; ());
        for &(index, title) in entries {
            if title.is_empty() {
                let separator = msg!(class(c"NSMenuItem"), c"separatorItem"; Id);
                msg!(menu, c"addItem:", separator => Id; ());
                continue;
            }
            let item = msg!(menu, c"addItemWithTitle:action:keyEquivalent:", string(title) => Id,
                selector => Selector, string("") => Id; Id);
            msg!(item, c"setTarget:", target => Id; ());
            msg!(item, c"setTag:", index => usize; ());
        }
        msg!(status, c"setMenu:", menu => Id; ());
        msg!(menu, c"release"; ());
        msg!(app, c"finishLaunching"; ());
        ready();
        msg!(app, c"run"; ());
        msg!(bar, c"removeStatusItem:", status => Id; ());
        msg!(status, c"release"; ());
        msg!(target, c"release"; ());
    }
}
