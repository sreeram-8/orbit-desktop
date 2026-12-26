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
    filter:String,network:String,pub options:usize,pub search:String,
    pub props:Option<Properties>,pub hide_side:bool,
}
impl Extras{
    pub fn start()->Self{Self{loading:Some(worker(locations)),..Self::default()}}
    pub fn poll(&mut self,ctx:&Context,message:&mut String){
        if let Some(res)=poll(&mut self.loading){match res{Ok(l)=>self.locations=l,Err(e)=>*message=e}}
        if let Some(res)=poll(&mut self.bin){match res{Ok(rows)=>self.deleted=rows,Err(e)=>*message=e}}
        if self.loading.is_some()||self.bin.is_some(){ctx.request_repaint_after(Duration::from_millis(90));}
    }
    pub fn open(&mut self,page:usize){
        self.page=Some(page);self.filter.clear();
        if page==7&&self.bin.is_none(){self.bin=Some(worker(||recycle(None)));}
    }
    pub fn page_ui(&mut self,ui:&mut Ui,prefs:&mut Preferences,tab:&mut Tab){
        let page=self.page.unwrap();
        ui.horizontal(|ui|{
            if ui.button("←  Back").clicked(){self.page=None;}
            ui.heading(match page{7=>"Recycle Bin",8=>"Network",i=>TAGS[i].0});
            if page!=8{ui.add(TextEdit::singleline(&mut self.filter).hint_text("Filter items"));}
        });
        ui.separator();
        let q=self.filter.to_lowercase();
        if page==7{
            if self.bin.is_some(){ui.spinner();return;}
            ui.horizontal(|ui|{
                if ui.button("Refresh").clicked()||ui.input(|i|i.key_pressed(Key::F5)){self.open(7);}
                ui.weak(format!("{} deleted items",self.deleted.len()));
            });
            let rows:Vec<_>=self.deleted.iter().filter(|r|r.name.to_lowercase().contains(&q)).collect();
            ScrollArea::vertical().show_rows(ui,49.,rows.len(),|ui,range|{
                for i in range{
                    let row=rows[i];
                    ui.horizontal(|ui|{
                        if ui.add_enabled(self.bin.is_none(),Button::new("Restore")).clicked(){
                            let id=row.id.clone();self.bin=Some(worker(move||recycle(Some(id))));
                        }
                        ui.vertical(|ui|{
                            ui.strong(&row.name);
                            ui.weak(format!("{}    ·    {}    {}",row.origin,row.date,row.size));
                        });
                    });
                }
            });
        }else if page==8{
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
    pub path:PathBuf,name:String,tab:usize,walk:Option<Walk>,report:Option<walk::Report>,
    error:String,readonly:bool,hidden:bool,original:(bool,bool),
}
impl Properties{
    pub fn new(path:PathBuf)->Self{
        use std::os::windows::fs::MetadataExt;
        let attr=path.metadata().map(|m|m.file_attributes()).unwrap_or(0);
        let (readonly,hidden)=(attr&1!=0,attr&2!=0);
        Self{name:title(&path),tab:0,walk:path.is_dir().then(||Walk::start(path.clone(),None)),report:None,
            error:String::new(),readonly,hidden,original:(readonly,hidden),path}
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
        if let Some(res)=self.walk.as_mut().and_then(|w|poll(&mut w.job)){
            self.walk=None;match res{Ok(r)=>self.report=Some(r),Err(e)=>self.error=e}
        }
        if self.walk.is_some(){ctx.request_repaint_after(Duration::from_millis(120));}
        let mut close=false;let mut changed=false;
        let dialog=Modal::new(Id::new("properties")).show(ctx,|ui|{
            ui.set_width(510.);
            ui.heading(format!("{} — Properties",title(&self.path)));
            ui.add_space(10.);
            let Ok(meta)=self.path.metadata() else{ui.label("Item unavailable");close=ui.button("Close").clicked();return;};
            ui.horizontal(|ui|{
                let (r,_)=ui.allocate_exact_size(Vec2::splat(48.),Sense::hover());
                thumbs.item(ui,prefs,icons,&self.path,if meta.is_dir(){"Folder"}else{"EXE"},r.center(),46.);
                ui.add_enabled(self.path.parent().is_some(),TextEdit::singleline(&mut self.name).desired_width(418.));
            });
            ui.horizontal(|ui|{
                for (i,title) in ["General","Security","Sharing","Customize"].iter().enumerate(){ui.selectable_value(&mut self.tab,i,*title);}
            });
            ui.separator();
            ScrollArea::vertical().max_height((ctx.screen_rect().height()-255.).max(140.)).show(ui,|ui|{
                if self.tab==0{
                    egui::Frame::new().fill(TILE).corner_radius(8).inner_margin(14).show(ui,|ui|{
                        egui::Grid::new("metadata").spacing([36.,13.]).show(ui,|ui|{
                            let mut row=|name:&str,value:String|{ui.weak(name);ui.add(Label::new(value).wrap());ui.end_row();};
                            row("Type",if meta.is_dir(){"File folder".into()}else{self.path.extension().unwrap_or_default().to_string_lossy().to_uppercase()+" file"});
                            row("Location",self.path.parent().unwrap_or(&self.path).display().to_string());
                            let size=|n|format!("{}  ({n} bytes)",bytes(n));
                            if let Some(r)=&self.report{
                                row("Size",size(r.bytes));row("Size on disk",size(r.allocated));
                                row("Contains",format!("{} files, {} folders · {} skipped",r.files,r.folders,r.skipped));
                            }else if let Some(w)=&self.walk{row("Calculating",format!("{} items checked",w.visited()));}
                            else{row("Size",size(meta.len()));if let Some(n)=walk::allocation(&self.path){row("Size on disk",size(n));}}
                            for (label,d) in [("Created",meta.created()),("Modified",meta.modified()),("Accessed",meta.accessed())]{
                                if let Ok(t)=d{row(label,chrono::DateTime::<chrono::Local>::from(t).format("%d %b %Y   %I:%M %p").to_string());}
                            }
                        });
                    });
                    ui.add_space(10.);ui.strong("Attributes");
                    ui.checkbox(&mut self.readonly,"Read-only");ui.checkbox(&mut self.hidden,"Hidden");
                    if meta.is_dir(){ui.weak("Applies to this folder only. Contents are unchanged.");}
                }else if self.tab==3{
                    if ui.button("Choose Orbit icon…").clicked()&&prefs.choose(&self.path,None){*thumbs=Thumbs::default();}
                    if ui.button("Restore Windows icon").clicked(){prefs.custom.remove(&self.path);}
                }else{
                    ui.label("Use Windows Properties to review permissions and manage sharing.");
                    if ui.button("Open Windows Properties").clicked(){if let Err(e)=native(&self.path,Some("properties")){self.error=e;}}
                    if self.tab==2&&ui.button("Copy path").clicked(){ctx.copy_text(self.path.display().to_string());}
                }
            });
            if !self.error.is_empty(){ui.colored_label(RED,&self.error);}
            ui.separator();
            ui.horizontal(|ui|{
                for label in ["OK","Cancel","Apply"]{
                    if ui.add_sized([100.,31.],Button::new(label).fill(if label=="OK"{SELECT}else{TILE})).clicked(){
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
