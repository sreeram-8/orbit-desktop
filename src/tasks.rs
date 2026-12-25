use super::*;
use std::{collections::VecDeque, time::Instant};
use sysinfo::{System, Pid, ProcessesToUpdate};

struct Row {
    pid: Pid,
    start: u64,
    name: String,
    cpu: f32,
    memory: u64,
}

pub struct Tasks {
    system: System,
    samples: VecDeque<(f32, f32)>,
    rows: Vec<Row>,
    refresh: Instant,
    query: String,
    order: usize,
    confirm: Option<(Pid, u64, String)>,
    error: String,
}

impl Tasks {
    pub fn new() -> Self {
        let mut app = Self {
            system: System::new(), samples: VecDeque::new(), rows: vec![],
            refresh: Instant::now(), query: String::new(), order: 0, confirm: None, error: String::new(),
        };
        app.sample();
        app
    }

    fn sample(&mut self) {
        let sys = &mut self.system;
        sys.refresh_cpu_all();
        sys.refresh_memory();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let cores = sys.cpus().len().max(1) as f32;
        let ram = sys.used_memory() as f32 / sys.total_memory().max(1) as f32;
        self.samples.push_back((sys.global_cpu_usage()/100., ram));
        if self.samples.len() > 60 { self.samples.pop_front(); }
        self.rows = sys.processes().iter().map(|(&pid, p)| Row {
            pid, name: p.name().to_string_lossy().into_owned(), start: p.start_time(),
            cpu: p.cpu_usage()/cores, memory: p.memory(),
        }).collect();
        self.sort();
        self.refresh = Instant::now();
    }

    fn sort(&mut self) {
        self.rows.sort_by(|a,b| match self.order {
            0 => b.memory.cmp(&a.memory),
            1 => b.cpu.total_cmp(&a.cpu),
            _ => a.name.cmp(&b.name),
        }.then(a.pid.cmp(&b.pid)));
    }

    fn end(&mut self, pid: Pid, start: u64, name: &str) {
        self.system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        match self.system.process(pid) {
            Some(p) if start != 0 && p.start_time() == start && p.name().to_string_lossy() == name => {
                if !p.kill() { self.error = "Windows denied the request or the process exited.".into(); }
            }
            _ => self.error = "The process exited or changed. No request sent.".into(),
        }
        self.sample();
    }

    fn chart(&self, ui: &mut Ui, cpu: bool) {
        let color = if cpu { MINT } else { BLUE };
        let &(c, m) = self.samples.back().unwrap();
        let title = if cpu { format!("CPU     {:.1}%", c*100.) } else {
            format!("Memory     {:.1}%   /   {} used", m*100., bytes(self.system.used_memory()))
        };
        egui::Frame::new().fill(PANEL).corner_radius(12).inner_margin(12).show(ui, |ui| {
            ui.colored_label(color, RichText::new(title).size(17.));
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.), Sense::hover());
            let mut prev = None;
            for (i, &(c, m)) in self.samples.iter().rev().enumerate() {
                let value = if cpu { c } else { m };
                let p = pos2(r.right()-i as f32*r.width()/59., r.bottom()-value.clamp(0.,1.)*r.height());
                if let Some(last) = prev { ui.painter().line_segment([last,p], Stroke::new(2.,color)); }
                prev = Some(p);
            }
        });
    }
}

impl eframe::App for Tasks {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let interval = Duration::from_secs(1);
        if self.refresh.elapsed() >= interval { self.sample(); }
        ctx.request_repaint_after(interval.saturating_sub(self.refresh.elapsed()));
        CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(18)).show(ctx, |ui| {
            header(ui, "Tasks", "Files", &mut self.error);
            ui.columns(2, |cols| { self.chart(&mut cols[0], true); self.chart(&mut cols[1], false); });
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut self.query).hint_text("Process name or PID"));
                let old = self.order;
                ComboBox::from_id_salt("order").show_index(ui, &mut self.order, 3, |i| ["Memory","CPU","Name"][i]);
                if old != self.order { self.sort(); }
                ui.weak(format!("{} processes", self.rows.len()));
            });
            ui.separator();
            let q = self.query.to_lowercase();
            let rows: Vec<_> = self.rows.iter().filter(|r| r.name.to_lowercase().contains(&q) ||
                r.pid.to_string().contains(&q)).collect();
            ScrollArea::vertical().show_rows(ui, 32., rows.len(), |ui, range| {
                for i in range {
                    let r = rows[i];
                    ui.horizontal(|ui| {
                        ui.add_sized([ui.available_width()-410.,32.], Label::new(&r.name).truncate()).on_hover_text(&r.name);
                        ui.add_sized([88.,32.], Label::new(format!("PID {}",r.pid)));
                        ui.add_sized([80.,32.], Label::new(RichText::new(format!("{:.1}%",r.cpu)).color(MINT)));
                        ui.add_sized([104.,32.], Label::new(RichText::new(bytes(r.memory)).color(BLUE)));
                        let allowed = r.pid.as_u32() > 4 && r.pid.as_u32() != std::process::id() && r.start != 0;
                        if ui.add_enabled(allowed, Button::new("End task")).clicked() {
                            self.confirm = Some((r.pid, r.start, r.name.clone()));
                        }
                    });
                }
            });
        });
        if let Some((pid, start, name)) = self.confirm.clone() {
            Modal::new(Id::new("end")).show(ctx, |ui| {
                ui.heading(format!("End {name} (PID {pid})?"));
                ui.label("Unsaved work may be lost. Ending a system process can disrupt Windows.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() { self.confirm = None; }
                    if ui.button(RichText::new("End task").color(RED)).clicked() {
                        self.confirm = None;
                        self.end(pid, start, &name);
                    }
                });
            });
            if ctx.input(|i| i.key_pressed(Key::Escape)) { self.confirm = None; }
        }
    }
}
