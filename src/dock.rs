use super::*;
use crate::status::{Action, Status};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, time::Instant};
use sysinfo::System;

const LILAC: Color32 = Color32::from_rgb(173, 158, 255);
const DIM: Color32 = Color32::from_rgb(194, 191, 216);
const WHITE: Color32 = Color32::from_rgb(250, 249, 255);
const Y: f32 = 30.0;

#[derive(Default)]
pub struct Dock {
    windows: Vec<win::Window>,
    icons: HashMap<PathBuf, Option<TextureHandle>>,
    last: Option<Instant>,
    bounds: Option<(Pos2, Vec2)>,
    page: usize,
    system: System,
    history: VecDeque<f32>,
    status: Status,
    volume_until: Option<Instant>,
    timer: Option<Instant>,
    menu: bool,
    error: String,
}

fn rect(x: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(pos2(x+w/2., Y), vec2(w,h))
}

fn pill(p: &Painter, x: f32, w: f32, focus: bool) {
    let r = rect(x,w,if focus { 46. } else { 42. });
    for i in (1..=5).rev() {
        p.rect_filled(r.expand(i as f32).translate(vec2(0.,2.)), 30, Color32::from_black_alpha(10));
    }
    p.rect_filled(r, 25, Color32::from_rgba_unmultiplied(182,171,235, if focus { 155 } else { 96 }));
    p.rect_filled(r.shrink(1.), 24, Color32::from_rgba_unmultiplied(17,15,34,238));
    p.rect_filled(r.shrink(2.), 23, Color32::from_rgba_unmultiplied(109,88,209,if focus { 49 } else { 20 }));
    p.hline(x+21. ..=x+w-21., r.top()+1., Stroke::new(1.,Color32::from_white_alpha(30)));
}

fn label(p: &Painter, x: f32, y: f32, text: &str, size: f32, color: Color32) {
    p.text(pos2(x,y), Align2::CENTER_CENTER, text, FontId::proportional(size), color);
}

fn hit(ui: &mut Ui, key: impl std::hash::Hash, x: f32, w: f32, hint: &str) -> Response {
    let resp = ui.interact(rect(x,w,40.), Id::new(key), Sense::click()).on_hover_text(hint);
    if resp.hovered() {
        ui.painter().rect_filled(rect(x+1.,w-2.,35.), 18, Color32::from_white_alpha(18));
    }
    resp
}

fn speaker(p: &Painter, x: f32) {
    p.rect_filled(rect(x,5.,7.),1,WHITE);
    p.add(Shape::convex_polygon(vec![pos2(x+3.,Y-3.),pos2(x+9.,Y-7.),
        pos2(x+9.,Y+7.),pos2(x+3.,Y+3.)],WHITE,Stroke::NONE));
    p.add(Shape::line(vec![pos2(x+12.,Y-4.),pos2(x+14.,Y),pos2(x+12.,Y+4.)],Stroke::new(1.5,WHITE)));
}

impl Dock {
    fn poll(&mut self, now: Instant) {
        self.status.refresh();
        if self.last.is_some_and(|t| now.duration_since(t) < Duration::from_millis(450)) { return; }
        self.windows = win::windows();
        self.icons.retain(|path,_| self.windows.iter().any(|w| &w.path == path));
        self.system.refresh_cpu_usage();
        self.history.push_front(self.system.global_cpu_usage());
        self.history.truncate(26);
        self.last = Some(now);
    }

    fn launch(&mut self, name: &str) {
        if let Err(e) = launch(name) { self.error = e.to_string(); }
    }

    fn metrics(&mut self, ui: &mut Ui, x: f32) {
        let p = ui.painter().clone();
        pill(&p,x,110.,false);
        if hit(ui,"cpu",x,110.,"CPU usage · Open Tasks").clicked() { self.launch("tasks"); }
        label(&p,x+28.,Y,&format!("{:.0}%",self.history.front().copied().unwrap_or_default()),13.,WHITE);
        let points: Vec<_> = self.history.iter().enumerate().rev().map(|(i,value)| {
            pos2(x+97.-i as f32*1.8,Y+8.-value.clamp(0.,100.)*0.17)
        }).collect();
        if points.len()>1 { p.add(Shape::line(points,Stroke::new(1.6,LILAC))); }
    }

    fn controls(&mut self, ui: &mut Ui, x: f32, now: Instant) {
        let p = ui.painter().clone();
        pill(&p,x,158.,false);
        let available = self.status.current.volume.is_some();
        let button = hit(ui,"audio",x,36.,if available { "Volume" } else { "Open sound settings" });
        speaker(&p,x+12.);
        if button.clicked() {
            if available {
                self.menu = false;
                self.volume_until = Some(now+Duration::from_secs(4));
            } else if let Err(e) = win::open(std::ffi::OsStr::new("ms-settings:sound")) { self.error=e; }
        }
        if let Some(level) = self.status.current.battery {
            p.rect_filled(rect(x+39.,16.,9.),2,DIM);
            p.rect_filled(rect(x+40.,14.,7.),1,PANEL);
            p.rect_filled(rect(x+41.,12.*level as f32/100.,5.),1,WHITE);
            label(&p,x+73.,Y,&format!("{level}%"),11.,DIM);
        } else {
            label(&p,x+63.,Y,&chrono::Local::now().format("%a %d").to_string(),12.,DIM);
        }
        label(&p,x+123.,Y,&chrono::Local::now().format("%H:%M").to_string(),14.,WHITE);
    }

    fn center(&mut self, ui: &mut Ui, x: f32, w: f32, now: Instant, volume: bool) {
        let p = ui.painter().clone();
        pill(&p,x,w,true);
        let c = x+w/2.;
        if !self.error.is_empty() {
            if hit(ui,"error",x,w,&self.error).clicked() { self.error.clear(); }
            label(&p,c,Y,"Action failed · Dismiss",13.,WHITE);
        } else if self.menu {
            for (i, (title, hint)) in [("Files","Open Files"),("Tasks","Open Tasks"),
                (if self.timer.is_some() { "Cancel" } else { "5 min" },"Focus timer"),("Quit","Close dock")].iter().enumerate() {
                let left = x+i as f32*w/4.;
                if hit(ui,("choice",i),left,w/4.,hint).clicked() {
                    match i {
                        0 => self.launch("files"),
                        1 => self.launch("tasks"),
                        2 => self.timer = if self.timer.is_some() { None } else { Some(now+Duration::from_secs(300)) },
                        _ => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                    }
                    self.menu = false;
                }
                label(&p,left+w/8.,Y,title,12.,if i==3 { RED } else { WHITE });
            }
        } else if volume {
            speaker(&p,x+16.);
            let rail = rect(x+42.,w-96.,6.);
            let slider = ui.interact(rail.expand(9.),Id::new("level"),Sense::click_and_drag());
            let mut level = self.status.current.volume.unwrap_or_default();
            if slider.dragged() || slider.clicked() {
                if let Some(point) = slider.interact_pointer_pos() {
                    level = ((point.x-rail.left())/rail.width()).clamp(0.,1.);
                    self.status.send(Action::Volume(level));
                    self.volume_until = Some(now+Duration::from_secs(3));
                }
            }
            p.rect_filled(rail,3,Color32::from_rgb(68,60,101));
            p.rect_filled(rect(rail.left(),rail.width()*level,6.),3,LILAC);
            label(&p,x+w-28.,Y,&format!("{:.0}%",100.*level),12.,WHITE);
        } else if let Some(end) = self.timer {
            let secs = end.saturating_duration_since(now).as_secs_f32().ceil() as u64;
            let text = if secs == 0 { "Timer finished    ×".to_owned() } else {
                format!("Focus    {:02}:{:02}",secs/60,secs%60)
            };
            if hit(ui,"timer",x,w,if secs==0 { "Dismiss" } else { "Cancel timer" }).clicked() { self.timer=None; }
            label(&p,c,Y,&text,14.,if secs==0 { MINT } else { WHITE });
        } else if let Some(track) = &self.status.current.track {
            if hit(ui,"play",x,w,"Play / pause").clicked() { self.status.send(Action::Toggle); }
            let art = rect(x+11.,27.,27.);
            p.rect_filled(art,8,Color32::from_rgb(89,76,159));
            for i in 0..6 {
                p.circle_filled(art.center()+vec2((i-3) as f32*2.,(i as f32*1.3).sin()*4.),4.,if i<3 { BLUE } else { MINT });
            }
            let clipped = p.with_clip_rect(rect(x+46.,w-88.,36.));
            for (y, s, size, color) in [(Y-7.,track.title.as_str(),13.,WHITE),(Y+8.,track.artist.as_str(),11.,DIM)] {
                clipped.text(pos2(x+46.,y),Align2::LEFT_CENTER,s,FontId::proportional(size),color);
            }
            let time = ui.input(|i| i.time as f32);
            for i in 0..5 {
                let h = if track.playing { 5.+14.*(time*5.+i as f32*0.8).sin().abs() } else { 4. };
                p.rect_filled(rect(x+w-33.+i as f32*4.,3.,h),2,LILAC);
            }
            if track.playing { ui.ctx().request_repaint_after(Duration::from_millis(40)); }
        } else {
            if hit(ui,"focus",x,w,"Start a five-minute focus timer").clicked() {
                self.timer=Some(now+Duration::from_secs(300));
            }
            p.circle_stroke(pos2(c-51.,Y),7.,Stroke::new(1.5,LILAC));
            p.line_segment([pos2(c-51.,Y-4.),pos2(c-51.,Y)],Stroke::new(1.5,LILAC));
            label(&p,c+10.,Y,"Focus   5 min",13.,WHITE);
        }
    }

    fn apps(&mut self, ui: &mut Ui, x: f32, slots: usize) {
        let p = ui.painter().clone();
        let width = 88.+slots as f32*38.;
        pill(&p,x,width,false);
        if hit(ui,"grid",x+6.,38.,"Orbit menu").clicked() {
            self.menu = !self.menu;
            self.volume_until = None;
        }
        for i in 0..4 {
            p.rect_filled(Rect::from_center_size(pos2(x+20.+(i%2) as f32*10.,Y-5.+(i/2) as f32*10.),
                Vec2::splat(8.)),3,if i==1 { WHITE } else { LILAC });
        }
        if hit(ui,"files",x+44.,38.,"Open Files · RustyFiles").clicked() { self.launch("files"); }
        p.rect_filled(Rect::from_min_size(pos2(x+51.,Y-10.),vec2(12.,9.)),2,Color32::from_rgb(243,166,50));
        p.rect_filled(rect(x+51.,24.,16.).translate(vec2(0.,2.)),3,Color32::from_rgb(255,207,88));
        let pages = self.windows.len().div_ceil(slots).max(1);
        self.page = self.page.min(pages-1);
        for (i,window) in self.windows.iter().skip(self.page*slots).take(slots).enumerate() {
            let left = x+82.+i as f32*38.;
            let response = hit(ui,("window",window.id as usize),left,38.,&window.title);
            let t = ui.ctx().animate_bool_with_time(response.id,response.hovered(),0.14);
            let mid = pos2(left+19.,Y-1.-3.*t);
            let icon = self.icons.entry(window.path.clone()).or_insert_with(|| crate::icon::load(ui.ctx(), &window.path));
            if let Some(tex) = icon {
                p.image(tex.id(),Rect::from_center_size(mid,Vec2::splat(23.+4.*t)),
                    Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),WHITE);
            } else {
                let initial = window.title.chars().take(1).collect::<String>();
                label(&p,mid.x,mid.y,&initial,16.,BLUE);
            }
            let length = if window.active { 14. } else { 5. };
            p.rect_filled(Rect::from_center_size(pos2(mid.x,Y+16.),vec2(length,2.5)),2,
                if window.active { LILAC } else if window.minimized { Color32::DARK_GRAY } else { DIM });
            if response.clicked() { win::switch(window); }
        }
        let end = x+width+8.;
        pill(&p,end,80.,false);
        if pages>1 {
            if hit(ui,"next",end,42.,"Next group of windows").clicked() { self.page=(self.page+1)%pages; }
            label(&p,end+21.,Y,&format!("{}/{}",self.page+1,pages),12.,WHITE);
        } else {
            if hit(ui,"tasks",end,42.,"Open Tasks").clicked() { self.launch("tasks"); }
            p.circle_stroke(pos2(end+21.,Y),9.,Stroke::new(1.6,DIM));
            p.line_segment([pos2(end+21.,Y),pos2(end+26.,Y-5.)],Stroke::new(2.,LILAC));
        }
        p.vline(end+40.,Y-9. ..=Y+9.,Stroke::new(1.,Color32::from_white_alpha(45)));
        let quit = hit(ui,"quit",end+42.,36.,"Quit Orbit Dock");
        let ink = if quit.hovered() { RED } else { DIM };
        for dy in [-5.,5.] {
            p.line_segment([pos2(end+54.,Y-dy),pos2(end+64.,Y+dy)],Stroke::new(1.7,ink));
        }
        if quit.clicked() { ui.ctx().send_viewport_cmd(ViewportCommand::Close); }
    }
}

impl eframe::App for Dock {
    fn clear_color(&self, _: &Visuals) -> [f32;4] { [0.;4] }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let now = Instant::now();
        self.poll(now);
        ctx.request_repaint_after(Duration::from_millis(500));
        let scale = ctx.pixels_per_point();
        let area = win::work_area();
        let screen = area.as_ref().map_or(800.,|a| (a.right-a.left) as f32/scale);
        let cpu = screen >= 820.;
        let controls = screen >= 620.;
        let prefix = (if cpu { 118. } else { 0. }) + (if controls { 166. } else { 0. });
        let fixed = prefix+244.+8.+88.+88.+16.;
        let capacity = (((screen-fixed)/38.) as usize).clamp(1,14);
        let slots = self.windows.len().max(1).min(capacity);
        let size = vec2(fixed+38.*slots as f32,60.);
        if let Some(a) = area {
            let pos = pos2(a.left as f32/scale+(screen-size.x)/2.,a.bottom as f32/scale-65.);
            if self.bounds != Some((pos,size)) {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
                self.bounds=Some((pos,size));
            }
        }
        let volume = self.volume_until.is_some_and(|end| end>now) && self.status.current.volume.is_some();
        let target = if self.menu || volume || !self.error.is_empty() { 244. }
            else if let Some(end) = self.timer { if now>=end { 202. } else { 150. } }
            else if self.status.current.track.is_some() { 210. } else { 146. };
        let w = ctx.animate_value_with_time(Id::new("pill-width"),target,0.22);
        CentralPanel::default().frame(egui::Frame::NONE).show(ctx,|ui| {
            let start = 8.+(244.-w)/2.;
            if cpu { self.metrics(ui,start); }
            if controls { self.controls(ui,start+prefix-166.,now); }
            self.center(ui,start+prefix,w,now,volume);
            self.apps(ui,start+prefix+w+8.,slots);
        });
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.menu=false;
            self.volume_until=None;
            self.error.clear();
        }
    }
}
