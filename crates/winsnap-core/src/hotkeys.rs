//! 全局热键（GUI 与托盘版共用同一套行为）：Alt+方向键贴边、Alt+小键盘 1-9 定位、
//! Alt+滚轮缩放、Alt+T 置顶、暂停键暂停。
//!
//! 监听用 rdev 的全局键盘/滚轮事件，动作直接调 `win32` 的原语，
//! 不依赖托盘版的窗口或动画层。

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use rdev::{EventType, Key};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

use crate::shortcuts::{Hotkey, Shortcuts};
use crate::win32;

static PAUSED: AtomicBool = AtomicBool::new(false);

/// 当前生效的快捷键配置（设置改动后热更新，不用重启）
static SPEC: Mutex<Option<Shortcuts>> = Mutex::new(None);

/// 更新快捷键配置（设置页改动后调用）。
pub fn set_spec(spec: Shortcuts) {
    *SPEC.lock().unwrap() = Some(spec);
}

/// 是否处于暂停状态（暂停时不响应任何动作键）。
pub fn is_paused() -> bool {
    PAUSED.load(Ordering::Relaxed)
}

/// 安装全局热键监听（阻塞在独立线程里）。
pub fn spawn(spec: Shortcuts) {
    set_spec(spec.clone());
    std::thread::Builder::new()
        .name("winsnap-hotkeys".into())
        .spawn(move || {
            let mods: Arc<Mutex<HashSet<Key>>> = Arc::new(Mutex::new(HashSet::new()));
            let state = mods.clone();
            let _ = rdev::listen(move |event| handle(event, &state));
        })
        .ok();
}

fn handle(event: rdev::Event, mods: &Arc<Mutex<HashSet<Key>>>) {
    let spec = SPEC.lock().unwrap().clone().unwrap_or_default();
    match event.event_type {
        EventType::KeyPress(key) => {
            mods.lock().unwrap().insert(key);
            on_key(key, mods, &spec);
        }
        EventType::KeyRelease(key) => {
            mods.lock().unwrap().remove(&key);
        }
        EventType::Wheel { delta_y, .. } => {
            if alt_held(mods) && !is_paused() && spec.wheel {
                scale(delta_y);
            }
        }
        _ => {}
    }
}

fn alt_held(mods: &Arc<Mutex<HashSet<Key>>>) -> bool {
    let set = mods.lock().unwrap();
    set.contains(&Key::Alt) || set.contains(&Key::AltGr)
}

fn ctrl_held(mods: &Arc<Mutex<HashSet<Key>>>) -> bool {
    let set = mods.lock().unwrap();
    set.contains(&Key::ControlLeft) || set.contains(&Key::ControlRight)
}

fn on_key(key: Key, mods: &Arc<Mutex<HashSet<Key>>>, spec: &Shortcuts) {
    // 暂停键任何状态下都可用
    if is_key(&spec.pause, key) {
        PAUSED.store(!is_paused(), Ordering::Relaxed);
        return;
    }
    if is_paused() {
        return;
    }
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return;
    }
    let alt = alt_held(mods);
    let ctrl = ctrl_held(mods);
    if !alt || ctrl {
        return;
    }

    if spec.grid {
        if let Some(num) = key_to_num(key) {
            if let Some((x, y)) = win32::pos_by_key(num, hwnd) {
                win32::move_window_to(hwnd, x, y);
            }
            return;
        }
    }
    if spec.edge {
        let dir = match key {
            Key::LeftArrow => Some(0),
            Key::RightArrow => Some(1),
            Key::UpArrow => Some(2),
            Key::DownArrow => Some(3),
            _ => None,
        };
        if let Some(dir) = dir {
            move_edge(hwnd, dir);
            return;
        }
    }
    if is_key(&spec.topmost, key) {
        crate::ops::toggle_topmost_hwnd(hwnd.0 as isize);
    }
}

/// Alt+方向键：贴屏幕边，保持窗口尺寸（与托盘版一致）。
fn move_edge(hwnd: windows::Win32::Foundation::HWND, dir: u32) {
    let (l, t, r, b) = win32::get_window_rect(hwnd);
    let (w, h) = (r - l, b - t);
    let (sw, sh) = win32::screen_size();
    let (lo, to, ro, bo) = win32::get_dwm_frame_offsets(hwnd);
    let (nx, ny) = match dir {
        0 => (-lo, t),
        1 => (sw - w + ro, t),
        2 => (l, -to),
        3 => (l, sh - h + bo),
        _ => return,
    };
    win32::move_window_to(hwnd, nx, ny);
}

/// Alt+滚轮：等比缩放（每次 10%）。
fn scale(delta_y: i64) {
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.0.is_null() {
        return;
    }
    let factor = if delta_y > 0 { 1.1 } else { 0.9 };
    win32::scale_window(hwnd, factor);
}

/// 规格字符串里的键名是否就是这个键（修饰键已单独判断）。
fn is_key(spec: &str, key: Key) -> bool {
    let Some(hk) = Hotkey::parse(spec) else {
        return false;
    };
    key_name(key)
        .map(|name| name.eq_ignore_ascii_case(&hk.key))
        .unwrap_or(false)
}

fn key_name(key: Key) -> Option<&'static str> {
    Some(match key {
        Key::KeyT => "T",
        Key::KeyW => "W",
        Key::BackQuote => "`",
        _ => return None,
    })
}

fn key_to_num(key: Key) -> Option<char> {    let n = match key {
        Key::Kp1 | Key::Num1 => 1,
        Key::Kp2 | Key::Num2 => 2,
        Key::Kp3 | Key::Num3 => 3,
        Key::Kp4 | Key::Num4 => 4,
        Key::Kp5 | Key::Num5 => 5,
        Key::Kp6 | Key::Num6 => 6,
        Key::Kp7 | Key::Num7 => 7,
        Key::Kp8 | Key::Num8 => 8,
        Key::Kp9 | Key::Num9 => 9,
        _ => return None,
    };
    char::from_digit(n, 10)
}
