use super::*;
use raw_window_handle::{HasWindowHandle,RawWindowHandle};
use serde::{Deserialize,Serialize};
use std::collections::BTreeMap;

#[derive(Serialize,Deserialize,Clone,PartialEq)]
#[serde(default)]
pub struct Preferences {
    pub shelf_version:u8,pub tree:bool,pub bottom:bool,pub tags:BTreeMap<PathBuf,usize>,pub explorer:bool,pub extended:bool,pub dark:u8,pub accent:usize,pub delay:u64,pub single:bool,
    pub layout:Mode, pub size:u8, pub hidden:bool, pub extensions:bool, pub adaptive:bool, pub shelf:bool,
    pub glass:bool,
    pub opacity:u8,
    pub preview:bool,
    pub thumbnails:bool,
    pub restore:bool,
    pub folders:Vec<PathBuf>,
    pub active:usize,
    pub split:Option<usize>,
    pub custom:BTreeMap<PathBuf,PathBuf>,
    pub types:BTreeMap<String,PathBuf>,
}

impl Default for Preferences {
    fn default()->Self{
        Self{shelf_version:0,bottom:false,tree:false,tags:BTreeMap::new(),explorer:true,extended:true,dark:25,accent:4,delay:320,single:false,layout:Mode::Details,size:2,hidden:false,extensions:true,adaptive:false,shelf:true,glass:false,opacity:192,preview:false,thumbnails:true,restore:false,
            folders:Vec::new(),active:0,split:None,custom:BTreeMap::new(),types:BTreeMap::new()}
    }
}
fn switch(ui:&mut Ui,icon:&str,title:&str,note:&str,value:&mut bool){
    let width=ui.available_width();
    let h=if width<470.{82.}else{65.};
    let (r,res)=ui.allocate_exact_size(vec2(width,h),Sense::click());
    if res.clicked(){*value=!*value;}
    let painter=ui.painter();
    painter.rect_filled(r,9,if res.hovered(){Color32::from_gray(57)}else{TILE});
    painter.rect_stroke(r,9,Stroke::new(1.0_f32,Color32::from_gray(58)),StrokeKind::Inside);
    glyph(ui,r.left_center()+vec2(25.,0.),icon,17.,INK);
    let origin=r.left_center()+vec2(51.,0.);
    text(ui,origin-vec2(0.,11.),title,14.5,INK,width-128.);
    text(ui,origin+vec2(0.,11.),note,12.5,MUTED,width-128.);
    let center=r.right_center()-vec2(39.,0.);
    painter.rect_filled(Rect::from_center_size(center,vec2(38.,20.)),10,if *value{ui.visuals().hyperlink_color}else{Color32::from_gray(104)});
    painter.circle_filled(center+vec2(if *value{9.}else{-9.},0.),7.,if *value{SURFACE}else{INK});
    res.on_hover_text(note);
}

impl Preferences{
    fn path()->Option<PathBuf>{
        env::var_os("LOCALAPPDATA").map(|root|PathBuf::from(root).join("Orbit Desktop").join("files-settings.json"))
    }
    pub fn load()->Self{
        let mut prefs:Self=Self::path().and_then(|p|fs::read(p).ok()).and_then(|s|serde_json::from_slice(&s).ok()).unwrap_or_default();
        if prefs.shelf_version==0{prefs.shelf=true;prefs.shelf_version=1;}
        prefs
    }
    pub fn save(&self)->Result<(),String>{
        let path=Self::path().ok_or("No local application data directory")?;
        fs::create_dir_all(path.parent().unwrap()).map_err(|e|e.to_string())?;
        let bytes=serde_json::to_vec_pretty(self).map_err(|e|e.to_string())?;
        let tmp=path.with_extension(format!("{}.tmp",std::process::id()));
        fs::write(&tmp,bytes).and_then(|_|fs::rename(tmp,path)).map_err(|e|e.to_string())
    }
    pub fn color(&self,c:Color32,available:bool)->Color32{
        if !self.glass||!available{return c;}
        Color32::from_rgba_unmultiplied(c.r(),c.g(),c.b(),self.opacity.clamp(115,245))
    }
    pub fn set_icon(&mut self,item:&Entry,by_type:bool)->bool{
        self.choose(&item.path,by_type.then_some(&item.kind))
    }
    pub fn choose(&mut self,path:&Path,kind:Option<&String>)->bool{
        let Some(source)=rfd::FileDialog::new().set_title("Choose an Orbit icon")
            .add_filter("Icons and images",&["ico","png","jpg","jpeg","bmp","webp"]).pick_file() else{return false;};
        if let Some(k)=kind{self.types.insert(k.clone(),source);}
        else{self.custom.insert(path.to_owned(),source);}
        true
    }
    pub fn panel(&mut self,ui:&mut Ui,available:bool,preview:&mut bool,page:usize)->bool{
        let mut reset=false;
        match page{
        0=>{
            switch(ui,"\u{e718}","Explorer pins","Include folders pinned in Windows Quick access.",&mut self.explorer);
            switch(ui,"\u{e8a1}","Preview pane","See a selected file without opening it.",preview);
            switch(ui,"\u{e74b}","Preview below files","Move the preview from the right side to the bottom.",&mut self.bottom);
            switch(ui,"\u{e8b7}","Folder tree","Expand nested folders in the sidebar.",&mut self.tree);
            switch(ui,"\u{e7b8}","Shelf","Collect items across folders with Ctrl+Shift+A.",&mut self.shelf);
        }
        1=>{
        ui.label("Accent colour");
        ui.horizontal_wrapped(|ui|{
            for (i,(name,c)) in extras::TAGS.iter().enumerate(){
                if ui.selectable_label(self.accent==i,RichText::new("●").color(*c).size(24.)).on_hover_text(*name).clicked(){self.accent=i;}
            }
        });
        ui.add(Slider::new(&mut self.dark,12..=48).text("Background brightness"));
        switch(ui,"\u{e790}","Liquid glass","Use the Windows acrylic backdrop where available.",&mut self.glass);
        if self.glass{
            if !available{ui.colored_label(MUTED,"Acrylic unavailable. Using solid panels.");}
            ui.horizontal(|ui|{
                ui.label("Clear");
                ui.add(Slider::new(&mut self.opacity,115..=245).show_value(false));
                ui.label("Solid");
            });
        }
        }
        2=>{switch(ui,"\u{e8a5}","Restore previous session","Save open folder paths and split panes on this PC.",&mut self.restore);}
        3=>{
            switch(ui,"\u{ed1a}","Hidden items","Show files and folders marked as hidden.",&mut self.hidden);
            switch(ui,"\u{e8a5}","File extensions","Include the extension in each file name.",&mut self.extensions);
            switch(ui,"\u{eb9f}","Image thumbnails","Preview supported images in larger views.",&mut self.thumbnails);
            switch(ui,"\u{e80a}","Adaptive layout","Switch to a list when the pane is narrow.",&mut self.adaptive);
            ui.add(Slider::new(&mut self.size,1..=5).text("Item size"));
        }
        4=>{switch(ui,"\u{e712}","Media and archive tools","Show ZIP and image conversion on right-click.",&mut self.extended);}
        5=>{switch(ui,"\u{e962}","Single-click opening","Open files and folders with one click.",&mut self.single);ui.label("Ctrl+T   New tab\nCtrl+F   Search\nF6   Split view\nAlt+Enter   Properties\nCtrl+Shift+C   Copy path");}
        6=>{ui.add(Slider::new(&mut self.delay,150..=1200).text("Search delay (ms)"));ui.weak("Press Enter to include subfolders. Combine ext:jpg,png with words or -exclusions.");}
        7=>{
        ui.weak("Right-click a file or folder to choose an image for it. A custom item icon takes priority over its file type. Keep the chosen image at its original path.");
        let mut remove_file=None;
        let mut remove_type=None;
        for (path,icon) in &self.custom{
            ui.horizontal(|ui|{
                if ui.small_button("Reset").clicked(){remove_file=Some(path.clone());}
                ui.add(Label::new(title(path)).truncate()).on_hover_text(format!("{}\n{}",path.display(),icon.display()));
            });
        }
        for (kind,icon) in &self.types {
            ui.horizontal(|ui|{
                if ui.small_button("Reset").clicked(){remove_type=Some(kind.clone());}
                ui.label(format!("{kind} files")).on_hover_text(icon.display().to_string());
            });
        }
        if let Some(path)=remove_file{self.custom.remove(&path);reset=true;}
        if let Some(kind)=remove_type{self.types.remove(&kind);reset=true;}
        if self.custom.is_empty()&&self.types.is_empty(){ui.weak("Using Windows icons");}
        ui.add_space(12.);
        ui.weak("Changes apply to Orbit Files only.");
        }
        _=>{ui.label(concat!("Orbit Files   ",env!("CARGO_PKG_VERSION")));ui.hyperlink("https://github.com/sreeram-8/orbit-desktop");}
        }
        reset
    }
}

// DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW / DWMSBT_NONE.
// Unsupported Windows versions keep opaque backgrounds.
pub fn backdrop(frame:&eframe::Frame,enabled:bool)->bool{
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let Ok(handle)=frame.window_handle() else{return false;};
    let RawWindowHandle::Win32(win)=handle.as_raw() else{return false;};
    let value:i32=if enabled{3}else{1};
    unsafe{DwmSetWindowAttribute(win.hwnd.get() as _,38,(&value as *const i32).cast(),4)>=0}
}
