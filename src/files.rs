use super::*;
use std::{fs, path::{Path, PathBuf}, sync::mpsc, thread, time::SystemTime};

struct Entry {
    path: PathBuf,
    name: String,
    folder: bool,
    size: u64,
    modified: Option<SystemTime>,
}

fn scan(path: &Path) -> std::io::Result<Vec<Entry>> {
    let mut rows = Vec::new();
    for item in fs::read_dir(path)? {
        let item = item?;
        let meta = item.metadata().ok();
        rows.push(Entry {
            path: item.path(), name: item.file_name().to_string_lossy().into_owned(),
            folder: item.path().is_dir(), size: meta.as_ref().map_or(0, |m| m.len()),
            modified: meta.and_then(|m| m.modified().ok()),
        });
    }
    Ok(rows)
}

struct Prompt {
    action: &'static str,
    target: PathBuf,
    name: String,
}

impl Prompt {
    fn apply(&self) -> Result<(), String> {
        if self.action == "Recycle" {
            return trash::delete(&self.target).map_err(|e| e.to_string());
        }
        let name = self.name.trim();
        if name.is_empty() || name.ends_with('.') || name.contains(&['/', '\\', ':'][..]) {
            return Err("Enter a single valid name.".into());
        }
        let dest = if self.action == "Rename" { self.target.with_file_name(name) }
                   else { self.target.join(name) };
        if dest.try_exists().map_err(|e| e.to_string())? { return Err("Name already exists.".into()); }
        if self.action == "Rename" { fs::rename(&self.target, dest) }
        else { fs::create_dir(dest) }.map_err(|e| e.to_string())
    }
}

pub struct Files {
    dir: PathBuf,
    address: String,
    history: Vec<PathBuf>,
    rows: Vec<Entry>,
    pending: Option<mpsc::Receiver<std::io::Result<Vec<Entry>>>>,
    selected: Option<usize>,
    query: String,
    sort: usize,
    prompt: Option<Prompt>,
    error: String,
    home: PathBuf,
}

impl Files {
    pub fn new() -> Self {
        let home = env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\"));
        let mut app = Self {
            dir: home.clone(), home, address: String::new(), history: vec![], rows: vec![],
            pending: None, selected: None, query: String::new(), sort: 0, prompt: None, error: String::new(),
        };
        app.load();
        app
    }

    fn load(&mut self) {
        self.address = self.dir.display().to_string();
        self.selected = None;
        self.error.clear();
        self.rows.clear();
        let path = self.dir.clone();
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        thread::spawn(move || { let _ = tx.send(scan(&path)); });
    }

    fn go(&mut self, path: PathBuf) {
        if path != self.dir {
            self.history.push(std::mem::replace(&mut self.dir, path));
            self.query.clear();
        }
        self.load();
    }

    fn order(&mut self) {
        self.selected = None;
        self.rows.sort_by_cached_key(|e| (
            !e.folder, std::cmp::Reverse(if self.sort == 1 { e.size } else { 0 }),
            std::cmp::Reverse(if self.sort == 2 { e.modified } else { None }),
            e.name.to_lowercase(),
        ));
    }

    fn content(&mut self, ui: &mut Ui) {
        header(ui, "Files", "Tasks", &mut self.error);
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.history.is_empty(), Button::new("Back")).clicked() {
                if let Some(p) = self.history.pop() { self.dir = p; self.query.clear(); self.load(); }
            }
            if ui.button("Up").clicked() {
                if let Some(p) = self.dir.parent() { self.go(p.to_owned()); }
            }
            let input = ui.add(TextEdit::singleline(&mut self.address).desired_width(ui.available_width()-150.));
            if ui.button("Go").clicked() || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                self.go(self.dir.join(self.address.trim().trim_matches('"')));
            }
            if ui.button("Refresh").clicked() { self.load(); }
        });
        ui.horizontal(|ui| {
            if ui.add(TextEdit::singleline(&mut self.query).hint_text("Filter this folder").desired_width(165.)).changed() {
                self.selected = None;
            }
            let old = self.sort;
            ComboBox::from_id_salt("sort").show_index(ui, &mut self.sort, 3, |i| ["Name","Largest","Newest"][i]);
            if old != self.sort { self.order(); }
            if ui.button("+ Folder").clicked() {
                self.prompt = Some(Prompt { action: "New folder", target: self.dir.clone(), name: String::new() });
            }
            if let Some(i) = self.selected {
                for action in ["Rename", "Recycle"] {
                    if ui.button(action).clicked() {
                        self.prompt = Some(Prompt { action, target: self.rows[i].path.clone(), name: self.rows[i].name.clone() });
                    }
                }
            }
        });
        ui.separator();
        let q = self.query.to_lowercase();
        let filtered: Vec<_> = self.rows.iter().enumerate().filter(|(_, e)| q.is_empty() || e.name.to_lowercase().contains(&q)).collect();
        if self.pending.is_some() { ui.spinner(); return; }
        ui.weak(format!("{} items    /    Double-click to open", filtered.len()));
        let mut open = None;
        ScrollArea::vertical().id_salt(&self.dir).show_rows(ui, 32., filtered.len(), |ui, range| {
            for row in range {
                let (i, e) = filtered[row];
                ui.horizontal(|ui| {
                    ui.colored_label(if e.folder { MINT } else { BLUE }, if e.folder { "DIR " } else { "FILE" });
                    let label = Button::new(e.name.as_str()).fill(if self.selected == Some(i) {
                        ui.visuals().selection.bg_fill
                    } else { PANEL }).truncate();
                    let resp = ui.add_sized([ui.available_width()-260.,32.], label).on_hover_text(&e.name);
                    if resp.clicked() { self.selected = Some(i); }
                    if resp.double_clicked() { open = Some((e.path.clone(), e.folder)); }
                    ui.allocate_ui(vec2(90., 22.), |ui| { if !e.folder { ui.weak(bytes(e.size)); } });
                    if let Some(t) = e.modified {
                        ui.weak(chrono::DateTime::<chrono::Local>::from(t).format("%d %b %Y  %H:%M").to_string());
                    }
                });
            }
        });
        if let Some((p, folder)) = open {
            if folder { self.go(p); }
            else if let Err(e) = win::open(p.as_os_str()) { self.error = e; }
        }
    }
}

impl eframe::App for Files {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(result) => {
                    self.pending = None;
                    match result {
                        Ok(rows) => { self.rows = rows; self.order(); }
                        Err(e) => self.error = e.to_string(),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => { self.pending = None; self.error = "Folder scan stopped.".into(); }
                Err(_) => ctx.request_repaint_after(Duration::from_millis(50)),
            }
        }
        SidePanel::left("places").exact_width(154.).resizable(false).show(ctx, |ui| {
            ui.add_space(14.);
            ui.colored_label(MUTED, "PLACES");
            for name in ["Home","Desktop","Downloads","Documents","Pictures","Music","Videos"] {
                let path = if name == "Home" { self.home.clone() } else { win::place(name).unwrap_or_else(|| self.home.join(name)) };
                if ui.selectable_label(self.dir == path, name).clicked() { self.go(path); }
            }
            ui.separator();
            ui.colored_label(MUTED, "DRIVES");
            for path in win::drives() {
                if ui.button(path.display().to_string()).clicked() { self.go(path); }
            }
            if ui.button("Browse...").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_folder() { self.go(p); }
            }
        });
        CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(16)).show(ctx, |ui| self.content(ui));
        if let Some(p) = &mut self.prompt {
            let mut apply = false;
            let mut cancel = false;
            Modal::new(Id::new("edit")).show(ctx, |ui| {
                ui.heading(p.action);
                ui.label(p.target.display().to_string());
                if p.action != "Recycle" { ui.text_edit_singleline(&mut p.name); }
                else { ui.label("Move this item and its contents to the Recycle Bin?"); }
                ui.horizontal(|ui| {
                    cancel = ui.button("Cancel").clicked();
                    apply = ui.button(p.action).clicked();
                });
            });
            if apply {
                match p.apply() {
                    Ok(()) => self.load(),
                    Err(e) => self.error = e,
                }
            }
            if apply || cancel || ctx.input(|i| i.key_pressed(Key::Escape)) { self.prompt = None; }
        }
    }
}
