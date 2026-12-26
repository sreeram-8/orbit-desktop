use super::*;
use integrations::*;
pub const TAGS:[(&str,Color32);7]=[
    ("Red",Color32::from_rgb(255,92,90)),("Orange",Color32::from_rgb(255,153,58)),
    ("Yellow",Color32::from_rgb(248,208,64)),("Green",Color32::from_rgb(56,205,132)),
    ("Blue",ACCENT),("Purple",Color32::from_rgb(184,134,255)),("Pink",Color32::from_rgb(255,123,189))];
#[derive(Default)]
pub struct Extras{
    pub locations:Locations,pub loading:Option<Job<Locations>>,
    pub bin:Option<Job<Vec<Deleted>>>,deleted:Vec<Deleted>,pub page:Option<usize>,
    pub(super) trash:super::bin::BinView,
    filter:String,network:String,pub options:usize,pub search:String,
    pub props:Option<Properties>,pub hide_side:bool,
}
impl Extras{
    pub fn start()->Self{Self{loading:Some(worker(locations)),..Self::default()}}
    pub fn poll(&mut self,ctx:&Context,message:&mut String){
        if let Some(res)=poll(&mut self.loading){match res{Ok(l)=>self.locations=l,Err(e)=>*message=e}}
        if let Some(res)=poll(&mut self.bin){match res{Ok(rows)=>{self.deleted=rows;self.trash.reset();},Err(e)=>*message=e}}
        if self.loading.is_some()||self.bin.is_some(){ctx.request_repaint_after(Duration::from_millis(90));}
    }
    pub fn open(&mut self,page:usize){
        self.page=Some(page);self.filter.clear();
        if page==7&&self.bin.is_none(){self.bin=Some(worker(||recycle(vec![])));}
    }
    pub fn page_ui(&mut self,ui:&mut Ui,prefs:&mut Preferences,tab:&mut Tab){
        let page=self.page.unwrap();
        if page==7{
            if self.trash.show(ui,&self.deleted,&mut self.bin){self.page=None;}
            return;
        }
        let filter_width=(ui.available_width()-240.).clamp(65.,240.);
        ui.horizontal(|ui|{
            if ui.button("←  Back").clicked(){self.page=None;}
            ui.heading(match page{7=>"Recycle Bin",8=>"Network",i=>TAGS[i].0});
            if page!=8{ui.add(TextEdit::singleline(&mut self.filter).desired_width(filter_width).hint_text("Filter items"));}
        });
        ui.separator();
        let q=self.filter.to_lowercase();
        if page==8{
            ui.label("Mapped drives and shared folders");
            ui.horizontal(|ui|{
                ui.add(TextEdit::singleline(&mut self.network).hint_text(r"\\server\share").desired_width(300.));
                if ui.add_enabled(self.network.starts_with(r"\\"),Button::new("Connect")).clicked(){
                    tab.go(self.network.clone().into());self.page=None;
                }
            });
            for path in &self.locations.network{
                if ui.button(path.display().to_string()).clicked(){tab.go(path.clone());self.page=None;}
            }
        }else{
            let mut remove=None;
            ScrollArea::vertical().show(ui,|ui|{
                for (path,&tag) in &prefs.tags{
                    if tag!=page||!title(path).to_lowercase().contains(&q){continue;}
                    ui.horizontal(|ui|{
                        if ui.small_button("Remove tag").clicked(){remove=Some(path.clone());}
                        if ui.button("Show in folder").clicked(){
                            if let Some(p)=path.parent(){tab.go(p.to_owned());self.page=None;}
                        }
                        if ui.link(path.display().to_string()).clicked(){
                            if path.is_dir(){tab.go(path.clone());self.page=None;}else{let _=win::open(path.as_os_str());}
                        }
                    });
                }
            });
            if let Some(p)=remove{prefs.tags.remove(&p);}
            if !prefs.tags.values().any(|&t|t==page){ui.weak("Right-click a file or folder and choose Tags to add it here.");}
        }
    }
}

pub fn menu(ui:&mut Ui,folder:bool,image:bool,cmd:&mut Option<Action>,extended:bool){
    ui.set_min_width(265.);
    ui.horizontal(|ui|{
        for (icon,hint,a) in [
            ("\u{e8c6}","Cut",Action::Cut),("\u{e8c8}","Copy",Action::Copy),("\u{e77f}","Paste here",Action::Paste),
            ("\u{e8ac}","Rename",Action::Rename),("\u{e72d}","Share",Action::Verb("ModernSharing")),
            ("\u{e74d}","Recycle",Action::Recycle),("\u{e90f}","Properties",Action::Props)]{
            if tool(ui,icon,hint,false,true){*cmd=Some(a);ui.close_menu();}
        }
    });
    ui.separator();
    let mut entries=vec![("\u{e8e5}    Open",Action::Open)];
    if !folder{entries.push(("\u{e8a7}    Open with…",Action::Verb("openas")));}
    entries.extend([("\u{e898}    Send to folder…",Action::Send),("\u{e71b}    Copy item path",Action::Path),("\u{e8c8}    Copy name",Action::Name)]);
    if extended{entries.push(("\u{f012}    Compress to ZIP…",Action::Zip));}
    for (label,a) in entries{if ui.button(label).clicked(){*cmd=Some(a);ui.close_menu();}}
    if extended&&image{
        ui.menu_button("\u{eb9f}    Convert",|ui|{
            for (ext,fmt) in [("png",image::ImageFormat::Png),("jpg",image::ImageFormat::Jpeg),("bmp",image::ImageFormat::Bmp),("webp",image::ImageFormat::WebP)]{
                if ui.button(ext.to_uppercase()).clicked(){*cmd=Some(Action::Convert(ext,fmt));ui.close_menu();}
            }
        });
    }
    ui.menu_button("\u{e8ec}    Tags",|ui|{
        for (i,(label,color)) in TAGS.iter().enumerate(){
            if ui.button(RichText::new(format!("●   {label}")).color(*color)).clicked(){*cmd=Some(Action::Tag(i));ui.close_menu();}
        }
        if ui.button("Clear tag").clicked(){*cmd=Some(Action::Tag(7));ui.close_menu();}
    });
    ui.menu_button("\u{e73a}    Select",|ui|{
        for (label,a) in [("All",Action::All),("None",Action::NoneSelected),("Invert",Action::Invert)]{
            if ui.button(label).clicked(){*cmd=Some(a);ui.close_menu();}
        }
    });
    if ui.button("\u{e90f}    Properties").clicked(){*cmd=Some(Action::Props);ui.close_menu();}
    if ui.button("\u{e712}    Show more options").clicked(){*cmd=Some(Action::Native);ui.close_menu();}
    ui.separator();
}

pub struct Properties{
    load:Option<Job<(fs::Metadata,Option<u64>)>>,meta:Option<fs::Metadata>,allocation:Option<u64>,
    pub path:PathBuf,name:String,tab:usize,walk:Option<Walk>,report:Option<walk::Report>,
    error:String,readonly:bool,hidden:bool,original:(bool,bool),
}
impl Properties{
    pub fn new(path:PathBuf)->Self{
        let source=path.clone();
        let load=Some(worker(move||{
            let meta=source.metadata().map_err(|e|e.to_string())?;
            let allocation=if meta.is_file(){walk::allocation(&source)}else{None};
            Ok((meta,allocation))
        }));
        Self{load,meta:None,allocation:None,name:title(&path),tab:0,walk:None,report:None,
            error:String::new(),readonly:false,hidden:false,original:(false,false),path}
    }
    fn apply(&mut self)->Result<(),String>{
        use windows_sys::Win32::Storage::FileSystem::*;
        use std::os::windows::ffi::OsStrExt;
        let wide:Vec<_>=self.path.as_os_str().encode_wide().chain([0]).collect();
        if self.original!=(self.readonly,self.hidden){
            unsafe{
                let old=GetFileAttributesW(wide.as_ptr());
                if old==INVALID_FILE_ATTRIBUTES||SetFileAttributesW(wide.as_ptr(),(old&!3)|self.readonly as u32|((self.hidden as u32)<<1))==0{
                    return Err(std::io::Error::last_os_error().to_string());
                }
            }
            self.original=(self.readonly,self.hidden);
        }
        if self.name!=title(&self.path){
            Prompt{paths:vec![self.path.clone()],action:"Rename",name:self.name.clone()}.apply()?;
            self.path=self.path.with_file_name(self.name.trim());
        }
        Ok(())
    }
    pub fn show(&mut self,ctx:&Context,prefs:&mut Preferences,thumbs:&mut Thumbs,icons:&mut Icons)->(bool,bool){
        if let Some(res)=poll(&mut self.load){
            match res{
                Ok((meta,allocation))=>{
                    use std::os::windows::fs::MetadataExt;
                    let attr=meta.file_attributes();
                    self.readonly=attr&1!=0;self.hidden=attr&2!=0;
                    self.original=(self.readonly,self.hidden);
                    if meta.is_dir(){self.walk=Some(Walk::start(self.path.clone(),None));}
                    self.meta=Some(meta);self.allocation=allocation;
                }
                Err(e)=>self.error=e,
            }
        }
        if self.load.is_some(){ctx.request_repaint_after(Duration::from_millis(40));}
        if let Some(res)=self.walk.as_mut().and_then(|w|poll(&mut w.job)){
            self.walk=None;match res{Ok(r)=>self.report=Some(r),Err(e)=>self.error=e}
        }
        if self.walk.is_some(){ctx.request_repaint_after(Duration::from_millis(120));}
        let mut close=false;let mut changed=false;
        let dialog=Modal::new(Id::new("properties")).show(ctx,|ui|{
            ui.set_width(550.);ui.add_space(6.);
            ui.add(Label::new(RichText::new(format!("{} — Properties",title(&self.path))).size(17.).strong()).truncate());
            ui.add_space(10.);
            let Some(meta)=self.meta.as_ref() else{if self.load.is_some(){ui.spinner();}else{ui.label(&self.error);}close=ui.button("Close").clicked();return;};
            ui.horizontal(|ui|{
                let (r,_)=ui.allocate_exact_size(Vec2::splat(48.),Sense::hover());
                thumbs.item(ui,prefs,icons,&self.path,if meta.is_dir(){"Folder"}else{"EXE"},r.center(),46.);
                ui.add_enabled(self.path.parent().is_some(),TextEdit::singleline(&mut self.name).desired_width(418.));
            });
            ui.horizontal(|ui|{
                for (i,title) in ["General","Security","Sharing","Customize"].iter().enumerate(){let (r,res)=ui.allocate_exact_size(vec2(131.,32.),Sense::click());
                    if res.clicked(){self.tab=i;}
                    if res.hovered(){ui.painter().rect_filled(r,6,TILE);}
                    ui.painter().text(r.center(),Align2::CENTER_CENTER,*title,FontId::proportional(14.),if self.tab==i{INK}else{MUTED});
                    if self.tab==i{ui.painter().hline(r.x_range(),r.bottom(),Stroke::new(2.0_f32,ACCENT));}}
            });
            ui.separator();
            ScrollArea::vertical().max_height((ctx.screen_rect().height()-255.).max(140.)).show(ui,|ui|{
                if self.tab==0{
                    egui::Frame::new().fill(TILE).corner_radius(8).inner_margin(14).show(ui,|ui|{
                        ui.set_width(500.);
                            let mut row=|name:&str,value:String|{
                                let (r,res)=ui.allocate_exact_size(vec2(500.,30.),Sense::hover());
                                text(ui,r.left_center()+vec2(4.,0.),name,14.,MUTED,136.);
                                text(ui,r.left_center()+vec2(152.,0.),&value,14.,INK,344.);
                                res.on_hover_text(value);
                                ui.painter().hline(r.x_range(),r.bottom(),Stroke::new(1.0_f32,EDGE));
                            };
                            row("Type",if meta.is_dir(){"File folder".into()}else{self.path.extension().unwrap_or_default().to_string_lossy().to_uppercase()+" file"});
                            row("Location",self.path.parent().unwrap_or(&self.path).display().to_string());
                            let size=|n|format!("{}  ({n} bytes)",bytes(n));
                            if let Some(r)=&self.report{
                                row("Size",size(r.bytes));row("Size on disk",size(r.allocated));
                                row("Contains",format!("{} files, {} folders · {} skipped",r.files,r.folders,r.skipped));
                            }else if let Some(w)=&self.walk{row("Calculating",format!("{} items checked",w.visited()));}
                            else{row("Size",size(meta.len()));if let Some(n)=self.allocation{row("Size on disk",size(n));}}
                            for (label,d) in [("Created",meta.created()),("Modified",meta.modified()),("Accessed",meta.accessed())]{
                                if let Ok(t)=d{row(label,chrono::DateTime::<chrono::Local>::from(t).format("%d %b %Y   %I:%M %p").to_string());}
                            }
                    });
                    ui.add_space(9.);
                    egui::Frame::new().fill(TILE).corner_radius(8).inner_margin(14).show(ui,|ui|{
                        ui.set_width(500.);
                        ui.horizontal(|ui|{
                            ui.label("Attributes");ui.add_space(48.);
                            ui.checkbox(&mut self.readonly,"Read-only");ui.add_space(10.);ui.checkbox(&mut self.hidden,"Hidden");
                            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                                if ui.button("Copy path").clicked(){ctx.copy_text(self.path.display().to_string());}
                            });
                        });
                        if meta.is_dir(){ui.weak("Applies to this folder only. Contents are unchanged.");}
                    });
                }else if self.tab==3{
                    if ui.button("Choose Orbit icon…").clicked()&&prefs.choose(&self.path,None){*thumbs=Thumbs::default();}
                    if ui.button("Restore Windows icon").clicked(){prefs.custom.remove(&self.path);}
                }else{
                    ui.label("Use Windows Properties to review permissions and manage sharing.");
                    if ui.button(if self.tab==1{"Manage access in Windows…"}else{"Manage folder sharing in Windows…"}).clicked(){
                        if let Err(e)=native(&self.path,Some("properties")){self.error=e;}
                    }
                    if self.tab==2&&ui.button("Copy path").clicked(){ctx.copy_text(self.path.display().to_string());}
                }
            });
            if !self.error.is_empty(){ui.colored_label(RED,&self.error);}
            ui.separator();
            ui.horizontal(|ui|{
                ui.add_space(225.);
                for label in ["OK","Cancel","Apply"]{
                    if ui.add_sized([100.,31.],Button::new(RichText::new(label).color(if label=="OK"{SURFACE}else{INK})).fill(if label=="OK"{ACCENT}else{TILE})).clicked(){
                        if label=="Cancel"{close=true;}else{
                            let old=self.path.clone();
                            match self.apply(){
                                Err(e)=>self.error=e,
                                Ok(())=>{
                                    if self.path!=old{
                                        if let Some(t)=prefs.tags.remove(&old){prefs.tags.insert(self.path.clone(),t);}
                                        if let Some(i)=prefs.custom.remove(&old){prefs.custom.insert(self.path.clone(),i);}
                                    }
                                    changed=true;close=label=="OK";
                                }
                            }
                        }
                    }
                }
            });
        });
        (close||dialog.should_close(),changed)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn recycle_layout_handles_long_paths_and_settings_pages(){
        let mut state=Extras::default();
        state.page=Some(7);
        for i in 0..32{
            state.deleted.push(Deleted{folder:false,timestamp:0,bytes:0,name:format!("sample-{i}.txt"),origin:"long path ".repeat(60),id:PathBuf::new(),size:"32 KB".into(),date:"26 December 2026".into()});
        }
        let ctx=Context::default();
        let mut prefs=Preferences::default();
        let mut tab=Tab::default();
        for width in [415.,1120.]{
            let input=RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(width,540.))),..Default::default()};
            let _=ctx.run(input,|ctx|{
                CentralPanel::default().show(ctx,|ui|{
                    state.page_ui(ui,&mut prefs,&mut tab);
                    assert!(ui.min_rect().width()<=width+1.);
                });
            });
        }
        for i in 0..9{
            let _=ctx.run(RawInput::default(),|ctx|{
                CentralPanel::default().show(ctx,|ui|{prefs.panel(ui,true,&mut false,i);});
            });
        }
    }
}
#[cfg(test)]
impl Extras{
    pub fn sample_bin(&mut self){
        self.page=Some(7);
        for (n,(name,folder,size)) in [("Presentation draft.pptx","Documents","4.2 MB"),("Mountain trail.jpg","Pictures","813 KB"),("Release notes.txt","Desktop","14 KB"),("Old exports","Downloads","38 MB"),("Project budget.xlsx","Documents","192 KB"),("Field recording.wav","Music","27 MB"),("UI sketches.png","Pictures","2.6 MB"),("Reference.pdf","Downloads","508 KB"),("Archive.zip","Desktop","57 MB")].into_iter().enumerate(){
            self.deleted.push(Deleted{folder:n==3,timestamp:10-n as i64,bytes:0,name:name.into(),origin:format!(r"C:\Users\Sample\{folder}"),date:format!("{} Dec 2026, 10:24",26-n/3),size:size.into(),id:name.into()});
        }
    }
}
