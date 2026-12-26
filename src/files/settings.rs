use super::*;
use raw_window_handle::{HasWindowHandle,RawWindowHandle};
use serde::{Deserialize,Serialize};
use std::collections::BTreeMap;

#[derive(Serialize,Deserialize,Clone,PartialEq)]
#[serde(default)]
pub struct Preferences {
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
        Self{layout:Mode::Details,size:2,hidden:false,extensions:true,adaptive:false,shelf:false,glass:false,opacity:192,preview:false,thumbnails:true,restore:false,
            folders:Vec::new(),active:0,split:None,custom:BTreeMap::new(),types:BTreeMap::new()}
    }
}
impl Preferences{
    fn path()->Option<PathBuf>{
        env::var_os("LOCALAPPDATA").map(|root|PathBuf::from(root).join("Orbit Desktop").join("files-settings.json"))
    }
    pub fn load()->Self{
        Self::path().and_then(|p|fs::read(p).ok()).and_then(|s|serde_json::from_slice(&s).ok()).unwrap_or_default()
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
    pub fn panel(&mut self,ui:&mut Ui,available:bool,preview:&mut bool)->bool{
        let mut reset=false;
        ui.horizontal(|ui|{
            ui.label(RichText::new("\u{e713}").color(ACCENT).size(20.));
            ui.heading("  Files settings");
        });
        ui.add_space(10.);
        ui.label(RichText::new("Appearance").strong());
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
        ui.add_space(9.);ui.separator();ui.add_space(9.);
        ui.label(RichText::new("Browsing").strong());
        ui.checkbox(preview,"Show the preview pane");
        ui.checkbox(&mut self.thumbnails,"Image thumbnails");
        ui.checkbox(&mut self.restore,"Reopen my tabs and split view at launch");
        ui.weak("When enabled, folder paths are saved on this PC.");
        ui.add_space(9.);ui.separator();ui.add_space(9.);
        ui.label(RichText::new("Personalized icons").strong());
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
