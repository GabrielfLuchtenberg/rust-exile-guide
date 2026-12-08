//! Read-only desktop state for the held stash overlay. Never grabs keys or injects input.
#[derive(Clone, Copy, Debug)]
pub struct GameFrame {
    pub origin: [f32; 2],
    pub size: [f32; 2],
    pub pointer: [f32; 2],
    pub mouse_down: bool,
    pub scale: f32,
}

fn game_title(title: &str) -> bool {
    let title = title.trim().to_ascii_lowercase();
    title.starts_with("path of exile 2")
        && title.len() <= 60
        && ![
            "chrome", "firefox", "discord", "youtube", "twitch", "brave", "edge", "opera",
            "vivaldi", "chromium",
        ]
        .iter()
        .any(|s| title.contains(s))
}

pub use native::Platform;

#[cfg(target_os = "macos")]
pub use native::show_in_fullscreen_space;

#[cfg(target_os = "windows")]
mod native {
    use super::*;
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowTextW(window: *mut c_void, text: *mut u16, len: i32) -> i32;
        fn GetAsyncKeyState(key: i32) -> i16;
        fn GetClientRect(window: *mut c_void, rect: *mut Rect) -> i32;
        fn ClientToScreen(window: *mut c_void, point: *mut Point) -> i32;
        fn GetCursorPos(point: *mut Point) -> i32;
        fn IsIconic(window: *mut c_void) -> i32;
        fn GetDpiForWindow(window: *mut c_void) -> u32;
        fn SetThreadDpiAwarenessContext(context: *mut c_void) -> *mut c_void;
    }
    pub struct Platform;
    impl Platform {
        pub fn new() -> Self {
            Self
        }
        pub fn held_game(&mut self) -> Option<GameFrame> {
            // SAFETY: Win32 output buffers have the documented layouts and lifetimes.
            unsafe {
                if GetAsyncKeyState(0x76) >= 0 {
                    return None;
                }
                let window = GetForegroundWindow();
                if window.is_null() || IsIconic(window) != 0 {
                    return None;
                }
                let mut title = [0u16; 256];
                let len = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
                if !game_title(&String::from_utf16_lossy(&title[..len.max(0) as usize])) {
                    return None;
                }
                // Scope DPI awareness to these coordinate queries; restore the UI thread afterwards.
                let previous = SetThreadDpiAwarenessContext((-4isize) as *mut c_void);
                let mut rect = Rect::default();
                let mut origin = Point::default();
                let mut pointer = Point::default();
                let valid = GetClientRect(window, &mut rect) != 0
                    && ClientToScreen(window, &mut origin) != 0
                    && GetCursorPos(&mut pointer) != 0;
                if !previous.is_null() {
                    SetThreadDpiAwarenessContext(previous);
                }
                if !valid || rect.right <= rect.left || rect.bottom <= rect.top {
                    return None;
                }
                Some(GameFrame {
                    origin: [origin.x as f32, origin.y as f32],
                    size: [
                        (rect.right - rect.left) as f32,
                        (rect.bottom - rect.top) as f32,
                    ],
                    pointer: [pointer.x as f32, pointer.y as f32],
                    mouse_down: GetAsyncKeyState(1) < 0,
                    scale: GetDpiForWindow(window) as f32 / 96.0,
                })
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod native {
    use super::*;
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ConnectionExt, KeyButMask, MapState},
        rust_connection::RustConnection,
    };
    pub struct Platform {
        connection: Option<(RustConnection, usize)>,
    }
    impl Platform {
        pub fn new() -> Self {
            Self {
                connection: x11rb::connect(None).ok(),
            }
        }
        pub fn held_game(&mut self) -> Option<GameFrame> {
            let (c, screen) = self.connection.as_ref()?;
            let root = c.setup().roots[*screen].root;
            let min = c.setup().min_keycode;
            let count = c.setup().max_keycode.checked_sub(min)?.checked_add(1)?;
            let mapping = c.get_keyboard_mapping(min, count).ok()?.reply().ok()?;
            let key = mapping
                .keysyms
                .chunks(mapping.keysyms_per_keycode as usize)
                .position(|row| row.contains(&0xffc4))?
                + min as usize;
            let keys = c.query_keymap().ok()?.reply().ok()?;
            if keys.keys[key / 8] & (1 << (key % 8)) == 0 {
                return None;
            }
            let atom = |name: &[u8]| {
                c.intern_atom(true, name)
                    .ok()?
                    .reply()
                    .ok()
                    .map(|v| v.atom)
                    .filter(|a| *a != 0)
            };
            let active = c
                .get_property(
                    false,
                    root,
                    atom(b"_NET_ACTIVE_WINDOW")?,
                    AtomEnum::WINDOW,
                    0,
                    1,
                )
                .ok()?
                .reply()
                .ok()?;
            let window = active.value32()?.next()?;
            if window == 0 {
                return None;
            }
            let title = atom(b"_NET_WM_NAME")
                .and_then(|name| {
                    c.get_property(false, window, name, AtomEnum::ANY, 0, 256)
                        .ok()?
                        .reply()
                        .ok()
                })
                .filter(|v| v.format == 8 && !v.value.is_empty())
                .or_else(|| {
                    c.get_property(false, window, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 256)
                        .ok()?
                        .reply()
                        .ok()
                })?;
            if title.format != 8 || !game_title(&String::from_utf8_lossy(&title.value)) {
                return None;
            }
            if c.get_window_attributes(window)
                .ok()?
                .reply()
                .ok()?
                .map_state
                != MapState::VIEWABLE
            {
                return None;
            }
            let geometry = c.get_geometry(window).ok()?.reply().ok()?;
            let origin = c
                .translate_coordinates(window, root, 0, 0)
                .ok()?
                .reply()
                .ok()?;
            let pointer = c.query_pointer(root).ok()?.reply().ok()?;
            if !pointer.same_screen || geometry.width == 0 || geometry.height == 0 {
                return None;
            }
            Some(GameFrame {
                origin: [origin.dst_x as f32, origin.dst_y as f32],
                size: [geometry.width as f32, geometry.height as f32],
                pointer: [pointer.root_x as f32, pointer.root_y as f32],
                mouse_down: pointer.mask.contains(KeyButMask::BUTTON1),
                scale: 1.0,
            })
        }
    }
}

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use std::{
        ffi::{c_char, c_void},
        ptr,
    };
    type Ref = *const c_void;
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Point {
        x: f64,
        y: f64,
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Size {
        width: f64,
        height: f64,
    }
    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct Rect {
        origin: Point,
        size: Size,
    }
    #[link(name = "objc")]
    unsafe extern "C" {
        fn objc_getClass(name: *const c_char) -> Ref;
        fn sel_registerName(name: *const c_char) -> Ref;
        fn objc_msgSend();
    }
    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
        fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
        fn CGEventCreate(source: Ref) -> Ref;
        fn CGEventGetLocation(event: Ref) -> Point;
        fn CGGetDisplaysWithPoint(
            point: Point,
            max: u32,
            displays: *mut u32,
            count: *mut u32,
        ) -> i32;
        fn CGDisplayBounds(display: u32) -> Rect;
        fn CGDisplayCopyDisplayMode(display: u32) -> Ref;
        fn CGDisplayModeGetWidth(mode: Ref) -> usize;
        fn CGDisplayModeGetPixelWidth(mode: Ref) -> usize;
        fn AXUIElementCreateApplication(pid: i32) -> Ref;
        fn AXUIElementCopyAttributeValue(element: Ref, attribute: Ref, value: *mut Ref) -> i32;
        fn AXValueGetValue(value: Ref, kind: i32, target: *mut c_void) -> bool;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(value: Ref);
        fn CFStringCreateWithCString(allocator: Ref, value: *const c_char, encoding: u32) -> Ref;
        fn CFStringGetCString(value: Ref, target: *mut c_char, size: isize, encoding: u32) -> bool;
    }
    struct Owned(Ref);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    CFRelease(self.0);
                }
            }
        }
    }
    unsafe fn attribute(element: Ref, name: &std::ffi::CStr) -> Option<Owned> {
        // SAFETY: the strings are valid C strings; AX returns a retained CF value.
        unsafe {
            let key = Owned(CFStringCreateWithCString(
                ptr::null(),
                name.as_ptr(),
                0x08000100,
            ));
            let mut value = ptr::null();
            if AXUIElementCopyAttributeValue(element, key.0, &mut value) != 0 || value.is_null() {
                None
            } else {
                Some(Owned(value))
            }
        }
    }
    pub struct Platform;
    impl Platform {
        pub fn new() -> Self {
            Self
        }
        pub fn held_game(&mut self) -> Option<GameFrame> {
            // SAFETY: Objective-C selectors have the explicitly typed signatures below;
            // all Core Foundation objects copied/created here are released by Owned.
            unsafe {
                if !CGEventSourceKeyState(0, 98) {
                    return None;
                } // kVK_F7
                let send: unsafe extern "C" fn(Ref, Ref) -> Ref =
                    std::mem::transmute(objc_msgSend as *const ());
                let send_pid: unsafe extern "C" fn(Ref, Ref) -> i32 =
                    std::mem::transmute(objc_msgSend as *const ());
                let workspace = send(
                    objc_getClass(c"NSWorkspace".as_ptr()),
                    sel_registerName(c"sharedWorkspace".as_ptr()),
                );
                let app = send(
                    workspace,
                    sel_registerName(c"frontmostApplication".as_ptr()),
                );
                if app.is_null() {
                    return None;
                }
                let pid = send_pid(app, sel_registerName(c"processIdentifier".as_ptr()));
                let ax = Owned(AXUIElementCreateApplication(pid));
                let window = attribute(ax.0, c"AXFocusedWindow")?;
                let title = attribute(window.0, c"AXTitle")?;
                let mut text = [0i8; 256];
                if !CFStringGetCString(title.0, text.as_mut_ptr(), text.len() as isize, 0x08000100)
                    || !game_title(&std::ffi::CStr::from_ptr(text.as_ptr()).to_string_lossy())
                {
                    return None;
                }
                let position = attribute(window.0, c"AXPosition")?;
                let dimensions = attribute(window.0, c"AXSize")?;
                let (mut origin, mut size) = (Point::default(), Size::default());
                if !AXValueGetValue(position.0, 1, (&mut origin as *mut Point).cast())
                    || !AXValueGetValue(dimensions.0, 2, (&mut size as *mut Size).cast())
                {
                    return None;
                }
                // Accessibility reports the window frame. Restrict to fullscreen windows,
                // where this is also the game client; never guess a decorated titlebar inset.
                let mut display = 0;
                let mut count = 0;
                if CGGetDisplaysWithPoint(origin, 1, &mut display, &mut count) != 0 || count == 0 {
                    return None;
                }
                let bounds = CGDisplayBounds(display);
                let fullscreen = attribute(window.0, c"AXFullScreen")
                    .is_some_and(|value| CFBooleanGetValue(value.0) != 0);
                let fills_display = (origin.x - bounds.origin.x).abs() <= 1.0
                    && (origin.y - bounds.origin.y).abs() <= 1.0
                    && (size.width - bounds.size.width).abs() <= 1.0
                    && (size.height - bounds.size.height).abs() <= 1.0;
                if !fullscreen && !fills_display {
                    return None;
                }
                let mode = Owned(CGDisplayCopyDisplayMode(display));
                let scale = if mode.0.is_null() || CGDisplayModeGetWidth(mode.0) == 0 {
                    1.0
                } else {
                    CGDisplayModeGetPixelWidth(mode.0) as f64 / CGDisplayModeGetWidth(mode.0) as f64
                };
                let event = Owned(CGEventCreate(ptr::null()));
                if event.0.is_null() {
                    return None;
                }
                let pointer = CGEventGetLocation(event.0);
                Some(GameFrame {
                    origin: [
                        origin.x as f32 * scale as f32,
                        origin.y as f32 * scale as f32,
                    ],
                    size: [
                        size.width as f32 * scale as f32,
                        size.height as f32 * scale as f32,
                    ],
                    pointer: [
                        pointer.x as f32 * scale as f32,
                        pointer.y as f32 * scale as f32,
                    ],
                    mouse_down: CGEventSourceButtonState(0, 0),
                    scale: scale as f32,
                })
            }
        }
    }
    pub fn show_in_fullscreen_space() {
        // SAFETY: egui calls this on the main thread. Only the app's own overlay window is changed.
        unsafe {
            let sel = |name: &std::ffi::CStr| sel_registerName(name.as_ptr());
            let send: unsafe extern "C" fn(Ref, Ref) -> Ref =
                std::mem::transmute(objc_msgSend as *const ());
            let count: unsafe extern "C" fn(Ref, Ref) -> usize =
                std::mem::transmute(objc_msgSend as *const ());
            let object_at: unsafe extern "C" fn(Ref, Ref, usize) -> Ref =
                std::mem::transmute(objc_msgSend as *const ());
            let set_behavior: unsafe extern "C" fn(Ref, Ref, usize) =
                std::mem::transmute(objc_msgSend as *const ());
            let app = send(
                objc_getClass(c"NSApplication".as_ptr()),
                sel(c"sharedApplication"),
            );
            let windows = send(app, sel(c"windows"));
            for index in 0..count(windows, sel(c"count")) {
                let window = object_at(windows, sel(c"objectAtIndex:"), index);
                let title = send(window, sel(c"title"));
                let mut name = [0i8; 64];
                if !title.is_null()
                    && CFStringGetCString(title, name.as_mut_ptr(), name.len() as isize, 0x08000100)
                    && std::ffi::CStr::from_ptr(name.as_ptr()) == c"Stash prices overlay"
                {
                    let desired = (1 << 0) | (1 << 8); // CanJoinAllSpaces | FullScreenAuxiliary
                    if count(window, sel(c"collectionBehavior")) != desired {
                        set_behavior(window, sel(c"setCollectionBehavior:"), desired);
                    }
                    break;
                }
            }
        }
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFBooleanGetValue(value: Ref) -> u8;
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
mod native {
    use super::GameFrame;
    pub struct Platform;
    impl Platform {
        pub fn new() -> Self {
            Self
        }
        pub fn held_game(&mut self) -> Option<GameFrame> {
            None
        }
    }
}

impl Default for Platform {
    fn default() -> Self {
        Self::new()
    }
}
