#![windows_subsystem = "windows"]

use eframe::egui::{self, *};
use std::{env, process::Command, time::Duration};

mod dock;
mod icon;
mod status;
mod files;
mod tasks;
mod win;

const BG: Color32 = Color32::from_rgb(17, 20, 27);
const PANEL: Color32 = Color32::from_rgb(28, 33, 43);
const MINT: Color32 = Color32::from_rgb(127, 234, 205);
const BLUE: Color32 = Color32::from_rgb(156, 186, 255);
const MUTED: Color32 = Color32::from_rgb(158, 170, 189);
const RED: Color32 = Color32::from_rgb(255, 142, 139);

fn main() -> eframe::Result {
    let mode = env::args_os().nth(1).unwrap_or_else(|| {
        if env::current_exe().is_ok_and(|p| p.file_stem() == Some(std::ffi::OsStr::new("Orbit-Files"))) {
            "files".into()
        } else { Default::default() }
    });
    let dock = mode != "files" && mode != "tasks";
    let title = if dock { "Orbit Dock" } else if mode == "files" { "Orbit Files" } else { "Orbit Tasks" };
    let viewport = if dock {
        ViewportBuilder::default().with_inner_size([740., 60.])
            .with_decorations(false).with_transparent(true).with_taskbar(false)
            .with_always_on_top().with_resizable(false)
    } else if mode == "files" {
        ViewportBuilder::default().with_inner_size([1210., 760.]).with_min_inner_size([820., 510.])
    } else {
        ViewportBuilder::default().with_inner_size([1060., 680.]).with_min_inner_size([780., 440.])
    };
    eframe::run_native(title, eframe::NativeOptions { viewport, ..Default::default() },
        Box::new(move |cc| {
            let ctx = &cc.egui_ctx;
            let mut v = Visuals::dark();
            v.panel_fill = BG;
            v.window_fill = PANEL;
            v.extreme_bg_color = BG;
            v.widgets.inactive.weak_bg_fill = PANEL;
            v.widgets.hovered.weak_bg_fill = Color32::from_rgb(48, 58, 73);
            v.selection.bg_fill = Color32::from_rgb(41, 83, 82);
            v.override_text_color = Some(Color32::from_rgb(232, 237, 246));
            ctx.set_visuals(v);
            ctx.style_mut(|s| {
                s.spacing.button_padding = vec2(11., 7.);
                s.spacing.item_spacing = vec2(8., 7.);
                s.text_styles.insert(TextStyle::Body, FontId::proportional(15.));
                s.text_styles.insert(TextStyle::Button, FontId::proportional(14.));
            });
            let app: Box<dyn eframe::App> = match title {
                "Orbit Files" => Box::new(files::Files::new(ctx)),
                "Orbit Tasks" => Box::new(tasks::Tasks::new()),
                _ => Box::new(dock::Dock::default()),
            };
            Ok(app)
        }))
}

fn launch(mode: &str) -> std::io::Result<()> {
    Command::new(env::current_exe()?).arg(mode).spawn().map(|_| ())
}

fn bytes(n: u64) -> String {
    let mut n = n as f64;
    for unit in ["B", "KB", "MB", "GB", "TB"] {
        if n < 1024. || unit == "TB" { return format!("{n:.1} {unit}"); }
        n /= 1024.;
    }
    unreachable!()
}

fn header(ui: &mut Ui, title: &str, other: &str, error: &mut String) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("O R B I T").strong().color(MINT));
        ui.separator();
        ui.heading(title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button(format!("Open {other}")).clicked() {
                if let Err(e) = launch(&other.to_lowercase()) { *error = e.to_string(); }
            }
        });
    });
    if !error.is_empty() {
        ui.horizontal_wrapped(|ui| {
            if ui.button("Dismiss").clicked() { error.clear(); }
            ui.colored_label(RED, error.as_str());
        });
    }
    ui.separator();
}
