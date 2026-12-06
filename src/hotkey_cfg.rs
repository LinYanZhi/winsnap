//! 托盘版的快捷键：启动时从 settings.shortcuts 读一次，映射成 rdev 按键。
//!
//! 改设置后需要重启托盘版才生效（GUI 里的提示也这么写）。

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use rdev::Key;
use winsnap_core::shortcuts::{Hotkey, Shortcuts};

static TOPMOST: Mutex<Option<Key>> = Mutex::new(None);
static PAUSE: Mutex<Option<Key>> = Mutex::new(None);

/// Alt+方向键快速贴边
pub static EDGE: AtomicBool = AtomicBool::new(true);
/// Alt+小键盘 1-9 九宫格定位
pub static GRID: AtomicBool = AtomicBool::new(true);
/// Alt+滚轮等比缩放
pub static WHEEL: AtomicBool = AtomicBool::new(true);

pub fn configure(s: &Shortcuts) {
    *TOPMOST.lock().unwrap() = parse_key(&s.topmost).or(Some(Key::KeyT));
    *PAUSE.lock().unwrap() = parse_key(&s.pause).or(Some(Key::BackQuote));
    EDGE.store(s.edge, Ordering::Relaxed);
    GRID.store(s.grid, Ordering::Relaxed);
    WHEEL.store(s.wheel, Ordering::Relaxed);
}

pub fn topmost_key() -> Option<Key> {
    *TOPMOST.lock().unwrap()
}

pub fn pause_key() -> Option<Key> {
    *PAUSE.lock().unwrap()
}

fn parse_key(spec: &str) -> Option<Key> {
    let hk = Hotkey::parse(spec)?;
    rdev_key(&hk)
}

fn rdev_key(hk: &Hotkey) -> Option<Key> {
    Some(match hk.rdev_name().as_str() {
        "BackQuote" => Key::BackQuote,
        "Space" => Key::Space,
        "KeyA" => Key::KeyA,
        "KeyB" => Key::KeyB,
        "KeyC" => Key::KeyC,
        "KeyD" => Key::KeyD,
        "KeyE" => Key::KeyE,
        "KeyF" => Key::KeyF,
        "KeyG" => Key::KeyG,
        "KeyH" => Key::KeyH,
        "KeyI" => Key::KeyI,
        "KeyJ" => Key::KeyJ,
        "KeyK" => Key::KeyK,
        "KeyL" => Key::KeyL,
        "KeyM" => Key::KeyM,
        "KeyN" => Key::KeyN,
        "KeyO" => Key::KeyO,
        "KeyP" => Key::KeyP,
        "KeyQ" => Key::KeyQ,
        "KeyR" => Key::KeyR,
        "KeyS" => Key::KeyS,
        "KeyT" => Key::KeyT,
        "KeyU" => Key::KeyU,
        "KeyV" => Key::KeyV,
        "KeyW" => Key::KeyW,
        "KeyX" => Key::KeyX,
        "KeyY" => Key::KeyY,
        "KeyZ" => Key::KeyZ,
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F6" => Key::F6,
        "F7" => Key::F7,
        "F8" => Key::F8,
        "F9" => Key::F9,
        "F10" => Key::F10,
        "F11" => Key::F11,
        "F12" => Key::F12,
        _ => return None,
    })
}
