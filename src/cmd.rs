//! winsnap CLI 模式（--cmd）— 一次性窗口控制命令，供 AI/脚本调用。
//!
//! 本文件只做参数解析与 JSON 输出；窗口查找、几何计算、设置与布局读写都在
//! `winsnap-core` 里，GUI 版复用同一套实现。
//!
//! 命令：
//!   winsnap --cmd snap --pid <n>|--title <s> --align left|right|center|full|left-edge|right-edge|proportional [--scale N] [--gap N]
//!   winsnap --cmd list [--pid N] [--title S] [--top N]
//!   winsnap --cmd screen
//!   winsnap --cmd restore --pid <n>|--title <s>
//!   winsnap --cmd topmost --hwnd <hex>|--pid <n>|--title <s> [--action toggle|on|off]
//!   winsnap --cmd settings [--set animate=on,snap-screen=off,snap-window=on,gap=8]
//!   winsnap --cmd layout list|show|apply|save|delete --name <s> [--zone N] [--zones "x,y,w,h;..."] [--pid N|--title S]
//! 输出：stdout JSON。

use winsnap_core::json::quote;
use winsnap_core::layouts::{Layout, LayoutStore, Zone};
use winsnap_core::ops;
use winsnap_core::settings::{self, Settings};

/// `--flag` 后面的值。
fn value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .map(|s| s.as_str())
}

fn number<T: std::str::FromStr>(args: &[String], flag: &str) -> Option<T> {
    value(args, flag).and_then(|s| s.parse::<T>().ok())
}

/// `--cmd <sub>` 之后紧跟的第二个词（用于 `layout list` 这类两级命令）。
fn after<'a>(args: &'a [String], anchor: &str) -> Option<&'a str> {
    args.iter().position(|a| a == anchor).and_then(|i| args.get(i + 1)).map(|s| s.as_str())
}

pub fn run(args: &[String]) -> i32 {
    let sub = after(args, "--cmd").unwrap_or("");
    let pid = number::<u32>(args, "--pid");
    let title = value(args, "--title");
    let align = value(args, "--align").unwrap_or("proportional");
    let scale = number::<f64>(args, "--scale").unwrap_or(-1.0);
    let gap = number::<i32>(args, "--gap").unwrap_or_else(|| Settings::load().gap);
    let top = number::<usize>(args, "--top").unwrap_or(100);
    // --hwnd 优先：list 输出的 hwnd 是十六进制，AI 工作流可 list→topmost 两步走
    let hwnd = value(args, "--hwnd").and_then(|s| {
        let s = s.trim_start_matches("0x").trim_start_matches("0X");
        u64::from_str_radix(s, 16).ok()
    });
    let action = value(args, "--action").unwrap_or("toggle");

    match sub {
        "screen" => {
            let (screen, work) = ops::screen();
            println!(
                "{{\"screen\":{{\"w\":{},\"h\":{}}},\"workArea\":{{\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}}}",
                screen.w, screen.h, work.x, work.y, work.w, work.h
            );
            0
        }
        "list" => {
            let wins = ops::list(pid, title, top);
            let mut out = String::from("{\"count\":");
            out.push_str(&wins.len().to_string());
            out.push_str(",\"windows\":[");
            for (i, w) in wins.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&format!(
                    "{{\"hwnd\":\"{:X}\",\"pid\":{},\"title\":{},\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
                    w.hwnd,
                    w.pid,
                    quote(&w.title),
                    w.x,
                    w.y,
                    w.w,
                    w.h
                ));
            }
            out.push_str("]}");
            println!("{out}");
            0
        }
        "snap" => {
            let placed = match ops::snap(pid, title, align, scale, gap) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            let r = placed.rect;
            println!(
                "{{\"hwnd\":\"{:X}\",\"pid\":{},\"title\":{},\"align\":\"{}\",\"rect\":{{\"x\":{},\"y\":{},\"w\":{},\"h\":{}}},\"ok\":{}}}",
                placed.window.hwnd,
                placed.window.pid,
                quote(&placed.window.title),
                align,
                r.x,
                r.y,
                r.w,
                r.h,
                placed.ok
            );
            0
        }
        "restore" => {
            let w = match ops::restore(pid, title) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            println!("{{\"hwnd\":\"{:X}\",\"pid\":{},\"restored\":true}}", w.hwnd, w.pid);
            0
        }
        "topmost" => {
            let out = match ops::topmost(hwnd.map(|h| h as isize), pid, title, action) {
                Ok(o) => o,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            println!(
                "{{\"hwnd\":\"{:X}\",\"title\":{},\"topmost\":{},\"action\":\"{}\",\"ok\":{}}}",
                out.hwnd,
                quote(&out.title),
                out.topmost,
                if out.ok { action } else { "noop" },
                out.ok
            );
            if out.ok { 0 } else { 3 }
        }
        "settings" => run_settings(args),
        "layout" => {
            let op = after(args, "layout").unwrap_or("list");
            run_layout(args, op, pid, title)
        }
        _ => {
            eprintln!("usage: winsnap --cmd screen|list|snap|restore|topmost|settings|layout ...");
            1
        }
    }
}

/// `--cmd settings [--set k=v,...]`
fn run_settings(args: &[String]) -> i32 {
    let mut s = Settings::load();
    if let Some(spec) = value(args, "--set") {
        if let Err(e) = apply_settings(&mut s, spec) {
            eprintln!("{e}");
            return 1;
        }
        if let Err(e) = s.save() {
            eprintln!("无法保存设置: {e}");
            return 4;
        }
    }
    println!(
        "{{\"animate\":{},\"snapScreen\":{},\"snapWindow\":{},\"gap\":{},\"path\":{}}}",
        s.animate,
        s.snap_screen,
        s.snap_window,
        s.gap,
        quote(&settings::path().display().to_string())
    );
    0
}

/// 解析 `animate=on,snap-screen=off,gap=10`。
fn apply_settings(s: &mut Settings, spec: &str) -> Result<(), String> {
    for pair in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (key, val) = pair
            .split_once('=')
            .ok_or_else(|| format!("设置项缺少 '='：{pair}"))?;
        let on = matches!(val.trim().to_lowercase().as_str(), "on" | "true" | "1" | "yes");
        match key.trim() {
            "animate" => s.animate = on,
            "snap-screen" => s.snap_screen = on,
            "snap-window" => s.snap_window = on,
            "gap" => {
                s.gap = val
                    .trim()
                    .parse::<i32>()
                    .map_err(|_| format!("gap 需要一个整数：{val}"))?
            }
            other => return Err(format!("未知设置项：{other}")),
        }
    }
    Ok(())
}

/// 单个布局的 JSON 对象。
fn layout_json(l: &Layout, user_defined: bool) -> String {
    let zones: Vec<String> = l
        .zones
        .iter()
        .map(|z| format!("{{\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}", z.x, z.y, z.w, z.h))
        .collect();
    format!(
        "{{\"name\":{},\"builtin\":{},\"zones\":[{}]}}",
        quote(&l.name),
        !user_defined,
        zones.join(",")
    )
}

/// `--cmd layout ...`
fn run_layout(args: &[String], op: &str, pid: Option<u32>, title: Option<&str>) -> i32 {
    let name = value(args, "--name").unwrap_or("");
    let mut store = LayoutStore::load();

    match op {
        "list" => {
            let user: Vec<&str> = store.layouts.iter().map(|l| l.name.as_str()).collect();
            let items: Vec<String> = store
                .effective()
                .iter()
                .map(|l| layout_json(l, user.contains(&l.name.as_str())))
                .collect();
            println!(
                "{{\"layouts\":[{}],\"path\":{}}}",
                items.join(","),
                quote(&winsnap_core::layouts::path().display().to_string())
            );
            0
        }
        "show" => match store.find(name) {
            Some(l) => {
                let user = store.layouts.iter().any(|x| x.name == l.name);
                println!("{}", layout_json(&l, user));
                0
            }
            None => {
                eprintln!("布局不存在: {name}");
                2
            }
        },
        "apply" => {
            let layout = match store.find(name) {
                Some(l) => l,
                None => {
                    eprintln!("布局不存在: {name}");
                    return 2;
                }
            };
            let index = number::<usize>(args, "--zone").unwrap_or(0);
            let placed = match ops::apply_layout_zone(pid, title, &layout, index) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            let r = placed.rect;
            println!(
                "{{\"hwnd\":\"{:X}\",\"pid\":{},\"title\":{},\"layout\":{},\"zone\":{},\"rect\":{{\"x\":{},\"y\":{},\"w\":{},\"h\":{}}},\"ok\":{}}}",
                placed.window.hwnd,
                placed.window.pid,
                quote(&placed.window.title),
                quote(&layout.name),
                index,
                r.x,
                r.y,
                r.w,
                r.h,
                placed.ok
            );
            0
        }
        "save" => {
            let spec = value(args, "--zones").unwrap_or("");
            let zones = match Zone::parse_list(spec) {
                Ok(z) => z,
                Err(e) => {
                    eprintln!("{e}");
                    return 1;
                }
            };
            let layout = Layout::new(name, zones);
            if let Err(e) = store.upsert(layout.clone()) {
                eprintln!("{e}");
                return 1;
            }
            if let Err(e) = store.save() {
                eprintln!("无法保存布局: {e}");
                return 4;
            }
            println!("{{\"saved\":{},\"zones\":{}}}", quote(&layout.name), layout.zones.len());
            0
        }
        "delete" => {
            if !store.remove(name) {
                eprintln!("没有可删除的用户布局: {name}");
                return 2;
            }
            if let Err(e) = store.save() {
                eprintln!("无法保存布局: {e}");
                return 4;
            }
            println!("{{\"deleted\":{}}}", quote(name));
            0
        }
        _ => {
            eprintln!("usage: winsnap --cmd layout list|show|apply|save|delete ...");
            1
        }
    }
}
