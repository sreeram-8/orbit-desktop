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
impl Preferences{
    fn path()->Option<PathBuf>{
        env::var_os("LOCALAPPDATA").map(|root|PathBuf::from(root).join("Orbit Desktop").join("files-settings.json"))
    }
    pub fn load()->Self{
        let mut prefs:Self=Self::path().and_then(|p|fs::read(p).ok()).and_then(|s|serde_json::from_slice(&s).ok()).unwrap_or_default();
        if prefs.shelf_version==0{prefs.shelf=true;prefs.shelf_version=1;let _=prefs.save();}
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
            ui.checkbox(&mut self.explorer,"Include Explorer Quick access folders");
            ui.checkbox(preview,"Show preview pane");
            ui.checkbox(&mut self.bottom,"Place preview at the bottom");ui.checkbox(&mut self.tree,"Folder tree");ui.checkbox(&mut self.shelf,"Show transfer shelf");
        }
        1=>{
        ui.label("Accent colour");
        ui.horizontal(|ui|{
            for (i,(name,c)) in extras::TAGS.iter().enumerate(){
                if ui.selectable_label(self.accent==i,RichText::new("●").color(*c).size(24.)).on_hover_text(*name).clicked(){self.accent=i;}
            }
        });
        ui.add(Slider::new(&mut self.dark,12..=48).text("Background brightness"));
        ui.checkbox(&mut self.glass,"Liquid glass");
        ui.weak("Use the Windows acrylic backdrop behind the Explorer layout.");
        if self.glass{
            if !available{ui.colored_label(MUTED,"Acrylic unavailable. Using solid panels.");}
            ui.horizontal(|ui|{
                ui.label("Clear");
                ui.add(Slider::new(&mut self.opacity,115..=245).show_value(false));
                ui.label("Solid");
            });
        }
        }
        2=>{ui.checkbox(&mut self.restore,"Reopen tabs and split view at launch");ui.weak("Tab paths are saved locally when enabled.");}
        3=>{
            ui.checkbox(&mut self.hidden,"Hidden items");ui.checkbox(&mut self.extensions,"File extensions");
            ui.checkbox(&mut self.thumbnails,"Image thumbnails");ui.checkbox(&mut self.adaptive,"Adapt layout to narrow panes");
            ui.add(Slider::new(&mut self.size,1..=5).text("Item size"));
        }
        4=>{ui.checkbox(&mut self.extended,"Show compression and image conversion actions");}
        5=>{ui.checkbox(&mut self.single,"Open items with a single click");ui.label("Ctrl+T   New tab\nCtrl+F   Search\nF6   Split view\nAlt+Enter   Properties\nCtrl+Shift+C   Copy path");}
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
