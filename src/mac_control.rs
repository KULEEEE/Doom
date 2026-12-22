use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
#[cfg(target_os = "macos")]
use std::os::unix::fs::DirBuilderExt;

#[cfg(target_os = "macos")]
pub(crate) mod display {
    use std::ffi::c_void;
    type Event = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Point {
        pub x: f64,
        pub y: f64,
    }
    #[repr(C)]
    pub struct Size {
        pub width: f64,
        pub height: f64,
    }
    #[repr(C)]
    pub struct Rect {
        pub origin: Point,
        pub size: Size,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayBounds(display: u32) -> Rect;
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGPreflightPostEventAccess() -> bool;
        fn CGEventCreateMouseEvent(source: Event, kind: u32, point: Point, button: u32) -> Event;
        fn CGEventCreateKeyboardEvent(source: Event, key: u16, down: bool) -> Event;
        fn CGEventKeyboardSetUnicodeString(event: Event, len: usize, text: *const u16);
        fn CGEventCreateScrollWheelEvent(source: Event, units: u32, count: u32, lines: i32, ...) -> Event;
        fn CGEventSetFlags(event: Event, flags: u64);
        fn CGEventPost(tap: u32, event: Event);
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(object: Event);
    }

    pub fn bounds() -> Size {
        unsafe { CGDisplayBounds(CGMainDisplayID()).size }
    }
    pub fn can_capture() -> bool {
        unsafe { CGPreflightScreenCaptureAccess() }
    }
    pub fn can_post() -> bool {
        unsafe { CGPreflightPostEventAccess() }
    }

    unsafe fn post_pair(down: Event, up: Event) -> bool {
        let ready = !down.is_null() && !up.is_null();
        for event in [down, up] {
            if !event.is_null() {
                if ready {
                    CGEventPost(0, event);
                }
                CFRelease(event);
            }
        }
        ready
    }

    pub fn click(point: Point) -> bool {
        unsafe {
            let source = std::ptr::null_mut();
            post_pair(
                CGEventCreateMouseEvent(source, 1, point, 0),
                CGEventCreateMouseEvent(source, 2, point, 0),
            )
        }
    }

    pub fn press_key(key: u16, flags: u64) -> bool {
        unsafe {
            let down = CGEventCreateKeyboardEvent(std::ptr::null_mut(), key, true);
            let up = CGEventCreateKeyboardEvent(std::ptr::null_mut(), key, false);
            for event in [down, up] {
                if !event.is_null() {
                    CGEventSetFlags(event, flags);
                }
            }
            post_pair(down, up)
        }
    }

    pub fn scroll(lines: i32) -> bool {
        unsafe {
            let event = CGEventCreateScrollWheelEvent(std::ptr::null_mut(), 1, 1, lines);
            if event.is_null() { return false; }
            CGEventPost(0, event);
            CFRelease(event);
            true
        }
    }

    pub fn type_text(text: &str) -> bool {
        for ch in text.chars() {
            let mut buf = [0; 2];
            let units = ch.encode_utf16(&mut buf);
            unsafe {
                let down = CGEventCreateKeyboardEvent(std::ptr::null_mut(), 0, true);
                let up = CGEventCreateKeyboardEvent(std::ptr::null_mut(), 0, false);
                for event in [down, up] {
                    if !event.is_null() {
                        CGEventKeyboardSetUnicodeString(event, units.len(), units.as_ptr());
                    }
                }
                if !post_pair(down, up) {
                    return false;
                }
            }
        }
        true
    }
}

#[cfg(target_os = "macos")]
async fn screen() -> Result<Value, Error> {
    if !display::can_capture() {
        return Err(Error(
            StatusCode::FORBIDDEN,
            "Screen Recording permission required",
        ));
    }
    let dir = dated_artifact_dir("scratch")?.join(format!("display-{}", Uuid::new_v4()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|_| invalid("Cannot create capture directory"))?;
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    let path = dir.join("display.jpg");
    let mut cmd = tokio::process::Command::new("/usr/sbin/screencapture");
    cmd.kill_on_drop(true)
        .args(["-x", "-m", "-t", "jpg"])
        .arg(&path);
    let result = tokio::time::timeout(std::time::Duration::from_secs(8), cmd.output())
        .await
        .map_err(|_| invalid("Screen capture timed out"))?
        .map_err(|_| invalid("Cannot start screen capture"))?;
    if !result.status.success() {
        return Err(invalid("Screen capture failed"));
    }
    let metadata = std::fs::metadata(&path).map_err(|_| invalid("No captured image"))?;
    if metadata.len() > 8 * 1024 * 1024 {
        return Err(invalid("Captured image too large"));
    }
    let bytes = std::fs::read(path).map_err(|_| invalid("Cannot read captured image"))?;
    let size = display::bounds();
    Ok(
        json!({"content":[{"type":"text","text":format!("Primary display: {} by {} logical points",size.width,size.height)},
                          {"type":"image","mimeType":"image/jpeg","data":STANDARD.encode(bytes)}]}),
    )
}

#[cfg(target_os = "macos")]
pub async fn call(input: &Value) -> Result<Value, Error> {
    let args = &input["arguments"];
    let sent = match input["name"].as_str() {
        Some("mac_permissions") => return Ok(json!({
            "screen_recording": display::can_capture(),
            "post_input_events": display::can_post()
        })),
        Some("mac_screen") => return screen().await,
        Some("mac_click" | "mac_type") if !display::can_post() => {
            return Err(Error(
                StatusCode::FORBIDDEN,
                "Accessibility permission required",
            ))
        }
        Some("mac_click") => {
            let size = display::bounds();
            let coordinate = |name: &str, limit: f64| {
                args[name]
                    .as_u64()
                    .map(|v| v as f64)
                    .filter(|v| *v < limit)
                    .ok_or_else(|| invalid("Point outside primary display"))
            };
            display::click(display::Point {
                x: coordinate("x", size.width)?,
                y: coordinate("y", size.height)?,
            })
        }
        Some("mac_type") => {
            let text = store::field(args, "text", 1024)?;
            if text.chars().any(char::is_control) {
                return Err(invalid("Expected printable text"));
            }
            display::type_text(text)
        }
        _ => return Err(missing()),
    };
    if !sent {
        return Err(invalid("Cannot create input event"));
    }
    Ok(json!({"posted":true}))
}

#[cfg(not(target_os = "macos"))]
pub async fn call(_: &Value) -> Result<Value, Error> {
    Err(missing())
}

#[cfg(not(target_os = "macos"))]
pub async fn input() -> StatusCode { StatusCode::NOT_FOUND }

#[cfg(target_os = "macos")]
pub async fn input(Json(data): Json<Value>) -> Api {
    if !display::can_capture() || !display::can_post() {
        return Err(Error(StatusCode::FORBIDDEN, "Accessibility permission required"));
    }
    let sent = match data["action"].as_str() {
        Some("click") => {
            let size = display::bounds();
            let coordinate = |key: &str| data[key].as_f64().filter(|v| (0.0..1.0).contains(v))
                .ok_or_else(|| invalid("Invalid coordinates"));
            display::click(display::Point { x: coordinate("x")? * size.width, y: coordinate("y")? * size.height })
        }
        Some("scroll") => display::scroll(data["lines"].as_i64().filter(|v| (-12..=12).contains(v))
            .ok_or_else(|| invalid("Invalid scroll"))? as i32),
        Some("text") => {
            let text = data["text"].as_str().filter(|v| v.len() <= 1024 && !v.chars().any(char::is_control))
                .ok_or_else(|| invalid("Invalid text"))?;
            display::type_text(text)
        }
        Some("enter") => display::press_key(36, 0),
        Some("backspace") => display::press_key(51, 0),
        Some("shortcut") => {
            const COMMAND: u64 = 1 << 20;
            const CONTROL: u64 = 1 << 18;
            let (key, flags) = match data["shortcut"].as_str() {
                Some("app-switch") => (48, COMMAND),
                Some("window-switch") => (50, COMMAND),
                Some("select-all") => (0, COMMAND),
                Some("mission-control") => (126, CONTROL),
                Some("previous-space") => (123, CONTROL),
                Some("next-space") => (124, CONTROL),
                _ => return Err(invalid("Invalid shortcut")),
            };
            display::press_key(key, flags)
        }
        _ => return Err(invalid("Invalid input")),
    };
    if !sent { return Err(invalid("Input failed")); }
    Ok(Json(json!({"posted":true})))
}

pub async fn locked() -> Json<bool> {
    #[cfg(target_os = "macos")]
    {
        let mut probe = tokio::process::Command::new("/usr/sbin/ioreg");
        probe.kill_on_drop(true).args(["-n", "Root", "-d1"]);
        if let Ok(Ok(result)) = tokio::time::timeout(std::time::Duration::from_secs(2), probe.output()).await {
            return Json(String::from_utf8_lossy(&result.stdout).contains(r#""CGSSessionScreenIsLocked"=Yes"#));
        }
    }
    Json(false)
}
