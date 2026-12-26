use super::*;
use std::{collections::BTreeSet, fs, path::{Path,PathBuf}};
mod data;
mod remote;
mod bin;
#[cfg(test)] mod visual_test;
mod workspace;
mod integrations;
mod extras;
use extras::*;
mod walk;
mod settings;
mod thumbs;
use settings::Preferences;
use thumbs::Thumbs;
use walk::Walk;
mod view;
use data::*;
use view::*;

#[derive(Clone,Copy,PartialEq,Eq,Hash,serde::Serialize,serde::Deserialize)]
pub enum Mode{Details,List,Cards,Grid,Photos,Columns}

struct Place {name:String,icon:&'static str,path:PathBuf}

#[derive(Default)]
struct Tab {
    path:PathBuf, back:Vec<PathBuf>, forward:Vec<PathBuf>,
    stream:remote::Stream,entries:Vec<Entry>, rows:Vec<usize>, scan:Option<Job<Vec<Entry>>>, error:String,
    selected:BTreeSet<usize>, anchor:Option<usize>, reveal:Option<usize>,
    search:Option<Walk>, deep:bool, summary:String, hidden:bool, pending:Option<std::time::Instant>,
    query:String, sort:usize, reverse:bool, edit:Option<String>, generation:u64,
}
impl Tab {
    fn home(&self)->bool{self.path.as_os_str().is_empty()}
    fn go(&mut self,path:PathBuf){
        if path!=self.path{
            self.back.push(std::mem::replace(&mut self.path,path));
            self.forward.clear();
            self.query.clear();
        }
        self.load();
    }
    fn load(&mut self){
        self.generation+=1;
        self.pending=None;self.search=None; self.deep=false; self.summary.clear();self.reveal=None;
        self.selected.clear();self.anchor=None;self.entries.clear();self.rows.clear();self.edit=None;
        self.error.clear();
        let dir=self.path.clone();
        let (sort,reverse)=(self.sort,self.reverse);
        self.stream.stop();
        self.scan=if self.home(){None}else if workspace::remote(&dir){
            self.entries=self.stream.cached(&dir);self.filter();
            Some(self.stream.start(dir,sort,reverse))
        }else{Some(worker(move||scan(dir).map(|list|sorted(list,sort,reverse))))};
    }
    fn find(&mut self){
        if self.home() || self.query.trim().is_empty() {return;}
        self.scan=None;self.stream.stop();
        self.entries.clear();self.rows.clear();
        self.error.clear();
        self.summary.clear();
        self.selected.clear();
        self.anchor=None;
        self.generation+=1;
        self.pending=None;self.deep=true;
        self.search=Some(Walk::start(self.path.clone(),Some((self.query.trim().to_lowercase(),self.hidden))));
    }
    fn order(&mut self){
        let (sort,reverse)=(self.sort,self.reverse);
        self.selected.clear();self.anchor=None;self.rows.clear();
        if self.search.is_some(){return;}
        if self.scan.is_some(){self.load();return;}
        let list=std::mem::take(&mut self.entries);
        self.scan=Some(worker(move||Ok(sorted(list,sort,reverse))));
    }
    fn filter(&mut self){
        let q=self.query.trim().to_lowercase();
        self.rows=matching(&self.entries,&q);
        if !self.hidden{self.rows.retain(|&i|!self.entries[i].hidden);}
    }
    fn select_missing(&mut self,names:&BTreeSet<String>){
        self.selected=self.rows.iter().copied().filter(|i|{
            !names.contains(&self.entries[*i].name.to_lowercase())
        }).collect();
        self.anchor=self.selected.first().copied();
        self.reveal=self.anchor;
        self.summary=format!("{} names missing from the other folder",self.selected.len());
    }
    fn paths(&self)->Vec<PathBuf>{
        self.selected.iter().map(|&i|self.entries[i].path.clone()).collect()
    }
    fn navigate(&mut self,ui:&mut Ui){
        ui.horizontal(|ui|{
            ui.spacing_mut().item_spacing.x=1.;
            if tool(ui,"\u{e72b}","Back  Alt+Left",false,!self.back.is_empty()) || ui.input(|i|i.modifiers.alt&&i.key_pressed(Key::ArrowLeft)){
                if let Some(p)=self.back.pop(){self.forward.push(std::mem::replace(&mut self.path,p));self.query.clear();self.load();}
            }
            if tool(ui,"\u{e72a}","Forward  Alt+Right",false,!self.forward.is_empty()) || ui.input(|i|i.modifiers.alt&&i.key_pressed(Key::ArrowRight)){
                if let Some(p)=self.forward.pop(){self.back.push(std::mem::replace(&mut self.path,p));self.query.clear();self.load();}
            }
            if tool(ui,"\u{e74a}","Up  Alt+Up",false,!self.home()) || ui.input(|i|i.modifiers.alt&&i.key_pressed(Key::ArrowUp)){
                self.go(self.path.parent().unwrap_or(Path::new("")).to_owned());
            }
            if tool(ui,"\u{e72c}","Refresh  F5",false,true)||ui.input(|i|i.key_pressed(Key::F5)){self.load();}
            ui.add_space(6.);
            let w=ui.available_width()-280.;
            let focus=ui.input(|i|i.modifiers.ctrl&&i.key_pressed(Key::L));
            if focus {self.edit=Some(self.path.display().to_string());}
            if let Some(address)=&mut self.edit{
                let resp=ui.add_sized([w,29.],TextEdit::singleline(address).id(ui.id().with("address-edit")));
                if focus {resp.request_focus();}
                if resp.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter)){
                    let path=PathBuf::from(address.trim().trim_matches('"'));
                    if path.is_absolute() || path.as_os_str().is_empty(){self.go(path);}
                    else {self.error="Enter an absolute folder path".into();self.edit=None;}
                }else if ui.input(|i|i.key_pressed(Key::Escape))||resp.lost_focus(){self.edit=None;}
            }else{
                let (r,res)=ui.allocate_exact_size(vec2(w,31.),Sense::hover());
                ui.painter().rect_filled(r,15,TILE);
                let mut x=r.left()+8.;
                let mut target=None;
                let mut pieces=Vec::new();
                let mut remaining=w-58.;
                for part in self.path.ancestors(){
                    if part.as_os_str().is_empty() {break;}
                    let name=title(part);
                    let len=ui.painter().layout_no_wrap(name.clone(),FontId::proportional(14.),INK).size().x+25.;
                    if len>remaining && !pieces.is_empty(){break;}
                    pieces.push((part.to_owned(),name,len.min(remaining)));remaining-=len;
                }
                glyph(ui,pos2(x+10.,r.center().y),"\u{e80f}",15.,ACCENT);
                if ui.interact(Rect::from_min_size(pos2(x,r.top()),vec2(23.,30.)),res.id.with("home"),Sense::click()).clicked(){target=Some(PathBuf::new());}
                x+=23.;
                if self.home(){text(ui,pos2(x+6.,r.center().y),"Home",14.,INK,60.);x+=52.;}
                for (path,name,len) in pieces.into_iter().rev(){
                    let cr=Rect::from_min_size(pos2(x,r.top()),vec2(len,30.));
                    let click=ui.interact(cr,res.id.with(&path),Sense::click());
                    glyph(ui,cr.left_center()+vec2(5.,0.),"\u{e76c}",10.,MUTED);
                    text(ui,cr.left_center()+vec2(16.,0.),&name,14.,if click.hovered(){ACCENT}else{INK},len-19.);
                    if click.clicked(){target=Some(path);}
                    x+=len;
                }
                if let Some(p)=target{self.go(p);}
                if ui.interact(Rect::from_min_max(pos2(x,r.top()),r.max),res.id.with("address"),Sense::click()).on_hover_text("Edit path   Ctrl+L").clicked(){
                    self.edit=Some(self.path.display().to_string());
                    ui.ctx().memory_mut(|m|m.request_focus(ui.id().with("address-edit")));
                }
            }
            ui.add_space(8.);
            ui.add_enabled_ui(!self.home(),|ui|{
                let resp=ui.add_sized([200.,31.],TextEdit::singleline(&mut self.query).hint_text("Search  (Ctrl+F)"))
                    .on_hover_text("Combine words, ext:pdf,docx, kind:folder or -draft. Enter includes subfolders.");
                if ui.input(|i|i.modifiers.ctrl&&i.key_pressed(Key::F)){resp.request_focus();}
                if resp.changed(){
                    self.selected.clear();self.anchor=None;
                    if self.deep && !self.query.trim().is_empty(){
                        self.search=None; self.scan=None; self.rows.clear(); self.entries.clear();
                        self.summary="Waiting for typing to finish…".into();
                        self.pending=Some(std::time::Instant::now());
                    }else if self.deep{self.load();}else{self.filter();}
                }
                if tool(ui,"\u{e721}","Search subfolders   Enter",self.deep,!self.query.trim().is_empty())
                    || (resp.lost_focus()&&ui.input(|i|i.key_pressed(Key::Enter))){self.find();}
                if tool(ui,"\u{e711}","Clear search",false,!self.query.is_empty()){
                    self.query.clear();self.load();
                }
            });
        });
    }
}

#[derive(Clone,Copy)]
enum Action { Props,Native,Verb(&'static str),Name,Zip,Convert(&'static str,image::ImageFormat),Send,Tag(usize),NoneSelected,Invert,NewText, New,Copy,Cut,Paste,Other,Rename,Recycle,Open,Tab,Path,All,Pin,Containing,Customize,TypeIcon,ResetIcon }

fn list(ui:&mut Ui,t:&mut Tab,icons:&mut Icons,prefs:&Preferences,thumbs:&mut Thumbs)->Option<Action>{
    let mut action=None;
    let width=ui.available_width()-15.;
    let date=if width>500.{151.}else{0.};
    let kind=if width>620.{85.}else{0.};
    let name=width-89.-date-kind;
    use Mode::{Details,List,Cards,Grid,Photos,Columns};
    let mode=if prefs.adaptive && width<410.{List}else{prefs.layout};
    let step=f32::from(prefs.size.clamp(1,5)-1);
    if mode==Details {
    let cols=[name,date,kind,89.];
    let (r,_)=ui.allocate_exact_size(vec2(width,28.),Sense::hover());
    let mut x=r.left();
    for (i,heading) in ["Name","Date modified","Type","Size"].iter().enumerate(){
        let w=cols[i]; if w==0.{continue;}
        let cell=Rect::from_min_size(pos2(x,r.top()),vec2(w,r.height()));
        let res=ui.interact(cell,ui.id().with(("sort",i)),Sense::click());
        if res.hovered(){ui.painter().rect_filled(cell,4,TILE);}
        text(ui,cell.left_center()+vec2(8.,0.),heading,12.,MUTED,w-12.);
        if t.sort==i {glyph(ui,cell.right_center()-vec2(13.,0.),if t.reverse^(i==1||i==3){"\u{e70d}"}else{"\u{e70e}"},10.,ACCENT);}
        if res.clicked(){t.reverse=t.sort==i&&!t.reverse;t.sort=i;t.order();}
        x+=w;
    }
    ui.separator();
    }
    if let Some(search)=&t.search{
        let n=search.visited();
        ui.horizontal(|ui|{
            ui.spinner();
            ui.label(format!("Searching subfolders   ·   {n} checked"));
            if ui.button("Stop").clicked(){t.query.clear();t.load();}
        });
        return None;
    }
    if !t.summary.is_empty(){ui.weak(&t.summary);}
    if !t.error.is_empty(){ui.colored_label(RED,&t.error);}
    if t.scan.is_some()||t.pending.is_some(){
        ui.horizontal(|ui|{
            ui.spinner();
            ui.weak(if t.entries.is_empty(){"Loading folder…"}else{"Refreshing folder preview…"});
        });
        if t.entries.is_empty(){return None;}
    }
    let visible=&t.rows;
    if visible.is_empty()&&t.error.is_empty(){ui.add_space(40.);ui.vertical_centered(|ui|{ui.weak(if t.query.is_empty(){"This folder is empty"}else{"No matching items"});});}
    let count=visible.len();
    let total:u64=t.selected.iter().map(|i|t.entries[*i].size).sum();
    let h=(ui.available_height()-33.).max(40.);
    let tile=if mode==Photos{112.+step*24.}else{64.+step*24.};
    let (min_width,row_h)=match mode{
        Grid|Photos=>(tile+42.,tile+58.),
        Cards=>(264.+step*18.,88.+step*10.),
        Columns=>(170.+step*20.,22.+step*5.),
        List=>(width.max(1.),22.+step*5.),
        Details=>(width.max(1.),24.+step*5.+if t.deep{18.}else{0.}),
    };
    let cols=((width/min_width) as usize).max(1);
    let row_h=if prefs.compact&&matches!(mode,Details|List|Columns){row_h-4.}else{row_h};
    let cell_width=width/cols as f32;
    let mut area=ScrollArea::vertical().id_salt((&t.path,t.generation,mode,prefs.size)).max_height(h).auto_shrink([false,false]);
    if let Some(index)=t.reveal.take(){
        if let Some(i)=visible.iter().position(|&n|n==index){
            let y=(i/cols) as f32*(row_h+ui.spacing().item_spacing.y);
            area=area.vertical_scroll_offset((y-h*0.35).max(0.));
        }
    }
    area.show_rows(ui,row_h,count.div_ceil(cols),|ui,range|{
        for row in range{
            let (strip,_)=ui.allocate_exact_size(vec2(width,row_h),Sense::hover());
            for col in 0..cols{
            let Some(&idx)=visible.get(row*cols+col) else{break;};
            let e=&t.entries[idx];
            let r=Rect::from_min_size(strip.min+vec2(col as f32*cell_width,0.),vec2(cell_width,row_h));
            let res=ui.interact(r,ui.id().with(("entry",t.generation,idx)),Sense::click_and_drag());
            if res.drag_started(){res.dnd_set_drag_payload(if t.selected.contains(&idx){t.selected.iter().map(|i|t.entries[*i].path.clone()).collect::<Vec<_>>()}else{vec![e.path.clone()]});}
            if res.clicked() || (res.secondary_clicked()&&!t.selected.contains(&idx)){
                let mods=ui.input(|i|i.modifiers);
                if !mods.ctrl {t.selected.clear();}
                if mods.shift{
                    let a=t.anchor.unwrap_or(idx);
                    t.selected.extend(visible.iter().copied().filter(|&n|n>=idx.min(a)&&n<=idx.max(a)));
                }else{
                    if !t.selected.insert(idx){t.selected.remove(&idx);}
                    t.anchor=Some(idx);
                }
            }
            if res.double_clicked()||(prefs.single&&res.clicked()&&!ui.input(|i|i.modifiers.any())){t.selected.clear();t.selected.insert(idx);action=Some(Action::Open);}
            if res.middle_clicked()&&e.folder{t.selected.clear();t.selected.insert(idx);action=Some(Action::Tab);}
            let sel=t.selected.contains(&idx);
            if sel||res.hovered(){ui.painter().rect_filled(r,6,if sel{ui.visuals().selection.bg_fill}else{TILE});}
            let label_name=if prefs.extensions||e.folder{&e.name[..]}else{
                e.path.file_stem().and_then(|s|s.to_str()).unwrap_or(&e.name)
            };
            if matches!(mode,Grid|Photos) {
                thumbs.draw(ui,prefs,icons,e,r.center_top()+vec2(0.,tile*0.5+5.),tile);
                let mut job=egui::text::LayoutJob::simple(label_name.to_owned(),FontId::proportional(13.),INK,cell_width-10.);
                job.wrap.max_rows=2;
                job.wrap.break_anywhere=true;
                job.wrap.overflow_character=Some('…');
                job.halign=Align::Center;
                let label=ui.painter().layout_job(job);
                ui.painter().with_clip_rect(ui.clip_rect().intersect(r)).galley(
                    r.center_top()+vec2(0.,tile+12.),label,INK);
            }else if mode!=Details{
                let size=row_h-if mode==Cards{28.}else{6.};
                let at=r.left_center()+vec2(size+14.,0.);
                thumbs.draw(ui,prefs,icons,e,r.left_center()+vec2(size*0.5+6.,0.),size);
                text(ui,at-vec2(0.,if mode==Cards{21.}else{0.}),label_name,14.,INK,cell_width-size-22.);
                if mode==Cards{
                    let info=if e.folder{"File folder".into()}else{format!("{}   ·   {}",e.kind,bytes(e.size))};
                    text(ui,at,&info,13.,MUTED,cell_width-size-22.);
                    text(ui,at+vec2(0.,19.),&e.modified(),12.5,MUTED,cell_width-size-22.);
                }
            }else{
            let origin=r.left_center()-vec2(0.,if t.deep{9.}else{0.});
            thumbs.draw(ui,prefs,icons,e,origin+vec2(16.,0.),16.+step*3.);
            if t.deep{
                let parent=e.path.parent().unwrap_or(Path::new("")).display().to_string();
                text(ui,origin+vec2(34.,19.),&parent,12.,MUTED,width-48.);
            }
            text(ui,origin+vec2(34.,0.),label_name,14.,INK,name-41.);
            text(ui,origin+vec2(name+8.,0.),&e.modified(),13.,MUTED,date-10.);
            text(ui,origin+vec2(name+date+8.,0.),&e.kind,13.,MUTED,kind-10.);
            if !e.folder{text(ui,origin+vec2(width-81.,0.),&bytes(e.size),13.,MUTED,82.);}
            }
            if let Some((_,color))=prefs.tags.get(&e.path).and_then(|&i|TAGS.get(i)){
                ui.painter().circle_filled(r.left_top()+vec2(6.,6.),4.,*color);
            }
            res.on_hover_text(e.path.display().to_string()).context_menu(|ui|{
                extras::menu(ui,e.folder,matches!(e.kind.as_str(),"PNG"|"JPG"|"JPEG"|"BMP"|"WEBP"|"GIF"|"ICO"),&mut action,prefs.extended);
                for (label,cmd) in [("Open folder in new tab",Action::Tab),("Open file location",Action::Containing),("Pin / unpin Quick access",Action::Pin),("Choose icon…",Action::Customize),("Choose icon for this file type…",Action::TypeIcon),("Reset item icon",Action::ResetIcon)]{
                    if matches!(cmd,Action::Tab|Action::Pin)&&!e.folder{continue;}
                    if matches!(cmd,Action::Containing)&&!t.deep{continue;}
                    if matches!(cmd,Action::Customize|Action::ResetIcon|Action::TypeIcon)&&t.selected.len()!=1{continue;}
                    if matches!(cmd,Action::TypeIcon)&&(e.folder||e.path.extension().is_none()){continue;}
                    if matches!(cmd,Action::ResetIcon)&&!prefs.custom.contains_key(&e.path){continue;}
                    if ui.button(label).clicked(){action=Some(cmd);ui.close_menu();}
                }
            });
            }
        }
    });
    ui.separator();
    ui.weak(if t.selected.is_empty(){format!("{count} items")}else{format!("{count} items    ·    {} selected    ·    {}",t.selected.len(),bytes(total))});
    action
}

pub struct Files {
    space:workspace::Workspace,renamed:Option<(PathBuf,PathBuf)>,extra:Extras,
    prefs:Preferences,saved:Preferences,settings:bool,thumbs:Thumbs,glass_applied:Option<bool>,glass_ok:bool,
    icons:Icons,pins:Vec<PathBuf>,closed:Vec<PathBuf>,size_job:Option<Walk>,
    tabs:Vec<Tab>,active:usize,other:Option<usize>,places:Vec<Place>,drives:Vec<Drive>,
    disks:Option<Job<Vec<Drive>>>,clip:Vec<PathBuf>,cut:bool,work:Option<Job<()>>,
    prompt:Option<Prompt>,message:String,preview:bool,preview_path:Option<PathBuf>,
    loading:Option<Job<Preview>>,texture:Option<TextureHandle>,description:String,
}

impl Files {
    pub fn new(ctx:&Context)->Self{
        setup(ctx);
        let home=PathBuf::from(env::var_os("USERPROFILE").unwrap_or_else(||"C:\\".into()));
        let mut places=vec![Place{name:"Personal".into(),path:home.clone(),icon:"\u{e77b}"}];
        for (name,icon) in [("Desktop","\u{e7f4}"),("Downloads","\u{e896}"),("Documents","\u{e8a5}"),("Pictures","\u{eb9f}"),("Music","\u{e8d6}"),("Videos","\u{e714}")]{
            places.push(Place{name:name.into(),path:win::place(name).unwrap_or_else(||home.join(name)),icon});
        }
        if let Some(path)=env::var_os("OneDrive"){places.push(Place{name:"OneDrive".into(),path:path.into(),icon:"\u{e753}"});}
        let prefs=Preferences::load();
        let start=env::args_os().nth(2).map(PathBuf::from).filter(|p|p.is_absolute());
        let resume=start.is_none()&&prefs.restore;
        let mut tabs=Vec::new();
        if resume{
            for p in prefs.folders.iter().take(24){
                if p.is_absolute()||p.as_os_str().is_empty(){
                    let mut t=Tab::default(); t.go(p.clone());tabs.push(t);
                }
            }
        }
        if tabs.is_empty(){
            let mut first=Tab::default();
            if let Some(path)=start{first.go(path);}
            tabs.push(first);
        }
        let active=if resume{prefs.active.min(tabs.len()-1)}else{0};
        let other=prefs.split.filter(|&i|resume&&i!=active&&i<tabs.len());
        Self{space:workspace::Workspace::default(),renamed:None,extra:Extras::start(),saved:prefs.clone(),preview:prefs.preview,prefs,settings:false,thumbs:Thumbs::default(),
            glass_applied:None,glass_ok:false,icons:Icons::new(),pins:walk::pins(),closed:Vec::new(),size_job:None,tabs,active,other,places,drives:vec![],disks:Some(worker(drives)),
            clip:vec![],cut:false,work:None,prompt:None,message:String::new(),
            preview_path:None,loading:None,texture:None,description:String::new()}
    }
    fn add(&mut self,path:PathBuf){
        let mut tab=Tab::default();tab.go(path);
        self.active=self.tabs.len();self.tabs.push(tab);
    }
    fn close(&mut self,index:usize){
        self.other=None;
        self.closed.push(self.tabs.remove(index).path);
        if self.closed.len()>20 {self.closed.remove(0);}
        if self.tabs.is_empty(){self.tabs.push(Tab::default());}
        if index<self.active||self.active>=self.tabs.len(){self.active=self.active.saturating_sub(1);}
    }
    fn split(&mut self){
        if self.other.take().is_none(){
            let mut tab=Tab::default();tab.go(self.tabs[self.active].path.clone());
            self.other=Some(self.tabs.len());self.tabs.push(tab);
        }
    }
    fn select(&mut self,index:usize){
        if self.other==Some(index){self.other=Some(self.active);}
        self.active=index;
    }
    fn handle(&mut self,ctx:&Context,cmd:Action){
        let tab=&mut self.tabs[self.active];
        let paths=tab.paths();
        let first=paths.first().cloned();
        match cmd {
            Action::Props=>if let Some(path)=first.or_else(||(!tab.home()).then(||tab.path.clone())){self.extra.props=Some(Properties::new(path));}
            Action::Native|Action::Verb(_)=>if let Some(p)=first{
                let verb=if let Action::Verb(v)=cmd{Some(v)}else{None};
                if let Err(e)=integrations::native(&p,verb){self.message=e;}
            }
            Action::Tag(i)=>for path in paths{if i<TAGS.len(){self.prefs.tags.insert(path,i);}else{self.prefs.tags.remove(&path);}},
            Action::NoneSelected=>tab.selected.clear(),
            Action::Invert=>tab.selected=tab.rows.iter().copied().filter(|i|!tab.selected.contains(i)).collect(),
            Action::Name=>ctx.copy_text(paths.iter().map(|p|title(p)).collect::<Vec<_>>().join("\r\n")),
            Action::NewText if !tab.home()=>self.prompt=Some(Prompt{action:"New text file",paths:vec![tab.path.clone()],name:"New document.txt".into()}),
            Action::Send if self.work.is_none()&&!paths.is_empty()=>if let Some(dest)=rfd::FileDialog::new().set_title("Send a copy to").pick_folder(){
                self.work=Some(worker(move||transfer(paths,dest,false)));
            }
            Action::Zip if self.work.is_none()&&!paths.is_empty()=>if let Some(dest)=rfd::FileDialog::new().set_directory(&tab.path).set_file_name("Archive.zip").add_filter("ZIP",&["zip"]).save_file(){
                self.work=Some(worker(move||integrations::compress(paths,dest)));
            }
            Action::Convert(ext,fmt) if self.work.is_none()=>if let Some(p)=first{
                if let Some(dest)=rfd::FileDialog::new().set_directory(&tab.path).set_file_name(format!("Converted.{ext}")).add_filter(ext,&[ext]).save_file(){
                    self.work=Some(worker(move||integrations::convert(p,dest,fmt)));
                }
            }
            Action::Customize|Action::TypeIcon|Action::ResetIcon if paths.len()==1=>{
                let e=&tab.entries[*tab.selected.first().unwrap()];
                if matches!(cmd,Action::ResetIcon){self.prefs.custom.remove(&e.path);}
                else if self.prefs.set_icon(e,matches!(cmd,Action::TypeIcon)){self.thumbs=Thumbs::default();}
            }
            Action::Pin=>if let Some(path)=first.filter(|p|p.is_dir()){
                if self.pins.contains(&path){self.pins.retain(|p|p!=&path);}
                else if self.places.iter().any(|p|p.path==path){self.message="This folder is already in Quick access".into();}
                else {self.pins.push(path);}
                if let Err(e)=walk::save_pins(&self.pins){self.message=e;}
            }
            Action::Containing=>if let Some(path)=first.and_then(|p|p.parent().map(Path::to_owned)){self.add(path);}
            Action::All=>tab.selected=tab.rows.iter().copied().collect(),
            Action::Copy|Action::Cut if first.is_some()=>{
                self.cut=matches!(cmd,Action::Cut);
                self.clip=paths;
            }
            Action::Other|Action::Paste if self.work.is_none()=>{
                let (items,target,cut)=if matches!(cmd,Action::Other){
                    let Some(i)=self.other else{return;};
                    (paths,self.tabs[i].path.clone(),false)
                }else{(self.clip.clone(),tab.path.clone(),self.cut)};
                if items.is_empty()||target.as_os_str().is_empty(){return;}
                self.message.clear();
                if cut{self.clip.clear();}
                self.work=Some(worker(move||transfer(items,target,cut)));
            }
            Action::Open=>if let Some(path)=first{
                if tab.selected.first().is_some_and(|i|tab.entries[*i].folder)||path.is_dir(){tab.go(path);}else if let Err(e)=win::open(path.as_os_str()){self.message=e;}
            }
            Action::Tab=>if let Some(p)=first.filter(|p|p.is_dir()){self.add(p);}
            Action::Path=>ctx.copy_text(paths.iter().map(|p|p.display().to_string()).collect::<Vec<_>>().join("\r\n")),
            Action::New if !tab.home()=>self.prompt=Some(Prompt{action:"New folder",paths:vec![tab.path.clone()],name:String::new()}),
            Action::Rename if paths.len()==1=>self.prompt=Some(Prompt{action:"Rename",name:title(&paths[0]),paths}),
            Action::Recycle if !paths.is_empty()=>self.prompt=Some(Prompt{action:"Recycle",paths,name:String::new()}),
            _=>{}
        }
    }
    fn toolbar(&mut self,ui:&mut Ui){
        let narrow=ui.available_width()<885.;
        if ui.available_width()<625.{
            ScrollArea::horizontal().id_salt("compact actions").show(ui,|ui|{
                ui.allocate_ui_with_layout(vec2(686.,34.),Layout::top_down(Align::Min),|ui|self.toolbar_full(ui,true));
            });
        }else{self.toolbar_full(ui,narrow);}
    }
    fn toolbar_full(&mut self,ui:&mut Ui,narrow:bool){
        let tab=&self.tabs[self.active];
        let mut dual=self.other.is_some();
        let mut sort=None;let mut filter=None;

        let mut split=false;
        let mut compare=false;
        let n=tab.selected.len();
        let ready=!tab.home() && self.work.is_none() && tab.scan.is_none();
        let mut cmd=None;
        ui.horizontal(|ui|{
            ui.spacing_mut().item_spacing.x=2.;
            ui.add_space(4.);
            ui.add_enabled_ui(ready,|ui|{
                ui.menu_button("\u{e710}  New  \u{e70d}",|ui|{
                    for (label,a) in [("Folder    Ctrl+Shift+N",Action::New),("Text document",Action::NewText)]{
                        if ui.button(label).clicked(){cmd=Some(a);ui.close_menu();}
                    }
                });
            });
            ui.separator();
            for (icon,hint,action,enabled) in [
                ("\u{e8c6}","Cut in Orbit  Ctrl+X",Action::Cut,n>0),
                ("\u{e8c8}","Copy in Orbit  Ctrl+C",Action::Copy,n>0),
                ("\u{e77f}","Paste in Orbit  Ctrl+V",Action::Paste,ready&&!self.clip.is_empty()),
                ("\u{e8ac}","Rename  F2",Action::Rename,n==1&&ready),
                ("\u{e72d}","Share",Action::Verb("ModernSharing"),n==1),
                ("\u{e74d}","Move to Recycle Bin  Del",Action::Recycle,n>0&&ready),
                ("\u{e90f}","Properties   Alt+Enter",Action::Props,ready&&n<=1)]{
                if narrow&&matches!(action,Action::Verb(_)|Action::Rename){continue;}
                if tool(ui,icon,hint,false,enabled){cmd=Some(action);}
            }
            ui.separator();
            ui.menu_button("\u{e712}  \u{e70d}",|ui|{
                for (label,a) in [("Select all",Action::All),("Select none",Action::NoneSelected),("Invert selection",Action::Invert),("Copy path",Action::Path),("Copy name",Action::Name),("Compress to ZIP…",Action::Zip),("Show more options",Action::Native)]{
                    if ui.button(label).clicked(){cmd=Some(a);ui.close_menu();}
                }
            });
            if self.other.is_none(){ui.add_space((ui.available_width()-410.).max(0.));}
            ui.menu_button("\u{e71c}",|ui|{
                for (name,q) in [("All items",""),("Folders","kind:folder"),("Files","kind:file"),("Images","ext:jpg,png,jpeg,bmp,webp,gif"),("Documents","ext:pdf,docx,doc,txt,md"),("Archives","ext:zip,rar,7z")]{
                    if ui.button(name).clicked(){filter=Some(q);ui.close_menu();}
                }
            });
            ui.menu_button(if narrow{"Sort"}else{"\u{e8cb}   Sort   \u{e70d}"},|ui|{
                for (i,name) in ["Name","Date modified","Type","Size"].iter().enumerate(){
                    if ui.selectable_label(tab.sort==i,*name).clicked(){sort=Some(i);ui.close_menu();}
                }
                ui.separator();
                if ui.button("Reverse order").clicked(){sort=Some(tab.sort);ui.close_menu();}
            });
            ui.menu_button(if narrow{"View"}else{"\u{e8a9}   View   \u{e70d}"},|ui|{
                use Mode::{Details,List,Cards,Grid,Photos,Columns};
                let p=&mut self.prefs;
                ui.set_min_width(325.);
                ui.strong("Layout");
                ui.horizontal(|ui|{
                    for (m,symbol,label) in [(Details,"\u{e9d5}","Details"),(List,"\u{e700}","List"),(Cards,"\u{e8fd}","Cards"),(Grid,"\u{e80a}","Grid"),(Photos,"\u{eb9f}","Photos"),(Columns,"\u{e8c9}","Columns")]{
                        let selected=p.layout==m;
                        let color=if selected{SURFACE}else{INK};
                        let (r,res)=ui.allocate_exact_size(vec2(52.,54.),Sense::click());
                        ui.painter().rect_filled(r,6,if selected{ACCENT}else if res.hovered(){EDGE}else{TILE});
                        glyph(ui,r.center()-vec2(0.,10.),symbol,16.,color);
                        ui.painter().text(r.center()+vec2(0.,12.),Align2::CENTER_CENTER,label,FontId::proportional(12.),color);
                        if res.clicked(){p.layout=m;if m==Photos{p.thumbnails=true;}}
                    }
                });
                ui.separator();
                ui.horizontal(|ui|{ui.label("Size");ui.spacing_mut().slider_width=235.;ui.add(Slider::new(&mut p.size,1..=5));});
                ui.separator();
                ui.checkbox(&mut p.hidden,"Hidden items");
                ui.checkbox(&mut p.extensions,"File extensions");
                ui.checkbox(&mut p.thumbnails,"Thumbnails");
                ui.checkbox(&mut p.adaptive,"Adaptive layout").on_hover_text("Use List in narrow panes");
                if ui.checkbox(&mut dual,"Dual pane").changed(){split=true;}
                ui.checkbox(&mut p.shelf,"Shelf").on_hover_text("Show items ready to copy or move");
            });
            if let Some(j)=self.other{
                let target=&self.tabs[j];
                let can_compare=ready&&!tab.deep&&!target.home()&&!target.deep
                    &&target.scan.is_none()&&target.error.is_empty()&&tab.error.is_empty();
                if ui.add_enabled(can_compare,Button::new("\u{e8ab}")).on_hover_text("Select names missing from the other folder").clicked(){compare=true;}
                if !narrow&&ui.add_enabled(n>0&&ready&&!target.home()&&!target.deep,Button::new("Copy across")).on_hover_text("Copy selection to the other pane").clicked(){cmd=Some(Action::Other);}
            }
            if self.work.is_some(){ui.spinner();}
            else if !self.clip.is_empty()&&ui.available_width()>330.{ui.weak(format!("{} to {}",self.clip.len(),if self.cut{"move"}else{"copy"}));}
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                if ui.add_enabled(self.other.is_none(),Button::new("\u{e8a1} Preview").fill(if self.preview&&self.other.is_none(){SELECT}else{SURFACE})).on_hover_text("Show or hide the selected item preview   Space").clicked(){self.preview=!self.preview;}
                split|=ui.add(Button::new("\u{e89f} Split").fill(if self.other.is_some(){SELECT}else{SURFACE})).on_hover_text("Open or close the second file pane   F6").clicked();
            });
        });
        if split{self.split();}
        if let Some(j)=self.other.filter(|_|compare){
            let names=self.tabs[j].entries.iter().map(|e|e.name.to_lowercase()).collect();
            self.tabs[self.active].select_missing(&names);
        }
        let tab=&mut self.tabs[self.active];
        if let Some(q)=filter{tab.query=q.into();tab.selected.clear();tab.anchor=None;if tab.deep{tab.load();}else{tab.filter();}}
        if let Some(i)=sort{tab.reverse=tab.sort==i&&!tab.reverse;tab.sort=i;tab.order();}

        if let Some(cmd)=cmd{self.handle(ui.ctx(),cmd);}
    }
    fn keys(&mut self,ctx:&Context){
        if self.settings||self.extra.props.is_some()||self.extra.page.is_some(){return;}
        if self.prompt.is_some()||ctx.wants_keyboard_input(){return;}
        let key=|k|ctx.input(|i|i.key_pressed(k));
        let ctrl=ctx.input(|i|i.modifiers.ctrl);
        if ctrl&&key(Key::B){self.extra.hide_side=!self.extra.hide_side;return;}
        if ctrl&&key(Key::A)&&ctx.input(|i|i.modifiers.shift){self.space.collect(self.tabs[self.active].paths());self.prefs.shelf=true;self.extra.hide_side=false;return;}
        if key(Key::Enter)&&ctx.input(|i|i.modifiers.alt){self.handle(ctx,Action::Props);return;}
        if ctrl&&key(Key::C)&&ctx.input(|i|i.modifiers.shift){self.handle(ctx,Action::Path);return;}
        if ctrl&&key(Key::Comma){self.settings=true;}
        if ctrl&&key(Key::N)&&!ctx.input(|i|i.modifiers.shift){
            if let Ok(exe)=env::current_exe(){
                if let Err(e)=Command::new(exe).arg("files").arg(&self.tabs[self.active].path).spawn(){self.message=e.to_string();}
            }
        }
        if ctrl&&key(Key::T){
            if ctx.input(|i|i.modifiers.shift){if let Some(p)=self.closed.pop(){self.add(p);}}
            else{self.add(PathBuf::new());}
        }
        if ctrl&&key(Key::Tab){self.select((self.active+1)%self.tabs.len());}
        if !ctrl&&!ctx.input(|i|i.modifiers.alt)&&(key(Key::ArrowDown)||key(Key::ArrowUp)){
            let tab=&mut self.tabs[self.active];
            let visible=&tab.rows;
            if !visible.is_empty(){
                let current=tab.anchor.and_then(|idx|visible.iter().position(|&n|n==idx));
                let pos=match current{
                    Some(i) if key(Key::ArrowDown)=>(i+1).min(visible.len()-1),
                    Some(i)=>i.saturating_sub(1),
                    None=>0,
                };
                if !ctx.input(|i|i.modifiers.shift){tab.selected.clear();}
                tab.selected.insert(visible[pos]);
                tab.anchor=Some(visible[pos]);
                tab.reveal=tab.anchor;
            }
        }
        if ctrl&&key(Key::W){self.close(self.active);}
        if key(Key::F6){self.split();}
        if key(Key::Space)&&self.other.is_none(){self.preview=!self.preview;}
        if key(Key::Escape){self.clip.clear();self.tabs[self.active].selected.clear();}
        let events=ctx.input(|i|i.events.clone());
        for event in events{
            match event{
                Event::Copy=>self.handle(ctx,Action::Copy),
                Event::Cut=>self.handle(ctx,Action::Cut),
                Event::Paste(_)=>self.handle(ctx,Action::Paste),
                _=>{}
            }
        }
        for (k,c,action) in [(Key::A,true,Action::All),(Key::C,true,Action::Copy),(Key::X,true,Action::Cut),(Key::V,true,Action::Paste),
            (Key::F2,false,Action::Rename),(Key::Delete,false,Action::Recycle),(Key::Enter,false,Action::Open)]{
            if ctrl==c&&key(k){self.handle(ctx,action);}
        }
        if ctrl&&key(Key::N)&&ctx.input(|i|i.modifiers.shift){self.handle(ctx,Action::New);}
    }
    fn inspect(&mut self,ui:&mut Ui){
        let tab=&self.tabs[self.active];
        let item=if tab.selected.len()==1{tab.selected.first().map(|i|&tab.entries[*i])}else{None};
        let path=item.map(|e|e.path.clone());
        if path!=self.preview_path{
            self.size_job=None;self.preview_path=path;self.texture=None;self.description.clear();
            self.loading=item.map(|e|{
                let (path,kind,size)=(e.path.clone(),e.kind.clone(),e.size);
                worker(move||preview(path,kind,size))
            });
        }
        if let Some(result)=poll(&mut self.loading){
            match result{
                Ok(Preview::Image(pic))=>self.texture=Some(ui.ctx().load_texture("preview",pic,TextureOptions::LINEAR)),
                Ok(Preview::Text(s))|Ok(Preview::Info(s))|Err(s)=>self.description=s,
            }
        }
        egui::Frame::new().inner_margin(14).show(ui,|ui|{
            if let Some(e)=item{
                ui.weak("Preview"); ui.add_space(6.);
                ui.label(RichText::new(&e.name).strong().size(16.));
                ui.weak(if e.folder{"Folder".into()}else{format!("{}    ·    {}",e.kind,bytes(e.size))});
                ui.weak(e.modified());ui.add_space(10.);ui.separator();ui.add_space(8.);
                if e.folder && self.loading.is_none(){
                    if let Some(walk)=&mut self.size_job{
                        let result=poll(&mut walk.job);
                        let stop=ui.button(format!("Stop counting  ·  {}",walk.visited())).clicked();
                        ui.ctx().request_repaint_after(Duration::from_millis(100));
                        if let Some(result)=result{
                            self.description=match result{
                                Ok(r)=>format!("{} in {} files\n{} skipped",bytes(r.bytes),r.files,r.skipped),
                                Err(e)=>e,
                            };
                            self.size_job=None;
                        }else if stop{self.size_job=None;}
                    }else if ui.button("Calculate folder size").clicked(){
                        self.size_job=Some(Walk::start(e.path.clone(),None));
                    }
                }
                if self.loading.is_some(){ui.spinner();ui.ctx().request_repaint_after(Duration::from_millis(60));}
                ScrollArea::vertical().id_salt(&e.path).show(ui,|ui|{
                    if let Some(t)=&self.texture{ui.add(egui::Image::new(t).max_width(ui.available_width()).corner_radius(8));}
                    else{ui.add(Label::new(RichText::new(&self.description).monospace().size(12.)).wrap());}
                });
            }else{
                ui.add_space(ui.available_height()*0.36);
                ui.vertical_centered(|ui|{
                    ui.label(RichText::new("\u{e8a1}").size(30.).color(MUTED));
                    ui.weak(if tab.selected.is_empty(){"Select an item to preview".into()}else{format!("{} items selected",tab.selected.len())});
                });
            }
        });
    }
    fn pane(&mut self,ui:&mut Ui,index:usize){
        let mut focus=false;
        let mut cmd=None;
        ui.push_id(index,|ui|{
            let tab=&mut self.tabs[index];
            if self.other.is_some(){
                let (r,res)=ui.allocate_exact_size(vec2(ui.available_width(),30.),Sense::click());
                ui.painter().rect_filled(r,6,if self.active==index{SELECT}else{TILE});
                let path=if tab.home(){"Home".into()}else{tab.path.display().to_string()};
                text(ui,r.left_center()+vec2(10.,0.),&path,13.,INK,r.width()-16.);
                if res.clicked(){focus=true;}
            }
            let inside=ui.input(|i|i.pointer.interact_pos().is_some_and(|p|ui.max_rect().contains(p))&&i.pointer.any_pressed());
            if inside{focus=true;}
            if tab.home(){
                let mut pins=self.pins.clone();
                if self.prefs.explorer{
                    for p in &self.extra.locations.pins{
                        if p.is_absolute()&&!pins.contains(p)&&!self.places.iter().any(|a|a.path==*p){pins.push(p.clone());}
                    }
                }
                if let Some(p)=home(ui,&self.places,&pins,&self.drives,&mut self.prefs,&mut self.thumbs,&mut self.icons){tab.go(p);focus=true;}
            }else{cmd=list(ui,tab,&mut self.icons,&self.prefs,&mut self.thumbs);}
        });
        if focus||cmd.is_some(){self.select(index);}
        if let Some(c)=cmd{self.handle(ui.ctx(),c);}
    }
}

impl eframe::App for Files {
    fn clear_color(&self,_:&Visuals)->[f32;4]{[0.;4]}
    fn update(&mut self,ctx:&Context,frame:&mut eframe::Frame){
        workspace::resize_edges(ctx);
        if self.glass_applied!=Some(self.prefs.glass){
            self.glass_ok=settings::backdrop(frame,self.prefs.glass);
            self.glass_applied=Some(self.prefs.glass);
        }
        let caption=format!("{} - Orbit Files",if self.settings{"Settings".into()}else if let Some(i)=self.extra.page{match i{7=>"Recycle Bin",8=>"Network",_=>TAGS[i].0}.into()}else{title(&self.tabs[self.active].path)});
        if self.space.caption!=caption{ctx.send_viewport_cmd(ViewportCommand::Title(caption.clone()));self.space.caption=caption;}
        self.extra.poll(ctx,&mut self.message);
        let accent=TAGS[self.prefs.accent.min(6)].1;
        if ctx.style().visuals.hyperlink_color!=accent{
            ctx.style_mut(|s|{s.visuals.selection.bg_fill=accent.gamma_multiply(0.38);s.visuals.hyperlink_color=accent;});
        }
        self.thumbs.update(ctx);
        if ctx.input(|i|i.key_pressed(Key::F5)){self.icons.clear();self.thumbs=Thumbs::default();self.preview_path=None;}
        if let Some(Ok(d))=poll(&mut self.disks){self.drives=d;}
        if let Some(result)=poll(&mut self.work){
            if result.is_ok(){self.space.shelf.retain(|p|!self.space.moving.contains(p));}
            self.space.moving.clear();
            if let Some((from,to))=self.renamed.take().filter(|_|result.is_ok()){
                if let Some(t)=self.prefs.tags.remove(&from){self.prefs.tags.insert(to.clone(),t);}
                if let Some(i)=self.prefs.custom.remove(&from){self.prefs.custom.insert(to.clone(),i);}
                if let Some(p)=self.pins.iter_mut().find(|p|**p==from){*p=to;let _=walk::save_pins(&self.pins);}
            }
            self.message=result.err().unwrap_or_default();
            for tab in &mut self.tabs{tab.stream=remote::Stream::default();tab.load();}
            self.preview_path=None;
            self.disks=Some(worker(drives));
        }
        for t in &mut self.tabs{
            if t.hidden!=self.prefs.hidden{
                t.hidden=self.prefs.hidden;t.selected.clear();t.anchor=None;
                if t.deep{t.find();}else{t.filter();}
            }
            if let Some(start)=t.pending{
                if start.elapsed()>=Duration::from_millis(self.prefs.delay){t.find();}
                else{ctx.request_repaint_after(Duration::from_millis(50));}
            }
            if let Some(result)=t.search.as_mut().and_then(|s|poll(&mut s.job)){
                t.search=None;
                match result{
                    Ok(r)=>{
                        t.summary=format!("Including subfolders   ·   {} skipped{}",r.skipped,if r.limited{"   ·   first 10,000 matches"}else{""});
                        t.entries=r.matches;
                        t.order();
                    }
                    Err(e)=>t.error=e,
                }
            }
            if let Some(r)=poll(&mut t.scan){
                t.stream.stop();
                let selected=t.paths();
                t.selected.clear();t.anchor=None;t.reveal=None;
                match r{
                    Ok(list)=>{
                        if workspace::remote(&t.path)&&!t.deep{t.stream.remember(&t.path,&list);}
                        t.entries=list;t.filter();
                        if !selected.is_empty(){
                            let keep:BTreeSet<_>=selected.into_iter().collect();
                            t.selected=t.rows.iter().copied().filter(|&i|keep.contains(&t.entries[i].path)).collect();
                        }
                    }
                    Err(e)=>{t.entries.clear();t.rows.clear();t.error=e;}
                }
            }else if t.entries.is_empty()&&t.scan.is_some(){
                if let Some(first)=t.stream.first(){t.entries=first;t.filter();}
            }
        }
        if self.disks.is_some()||self.work.is_some()||self.tabs.iter().any(|t|t.scan.is_some()||t.search.is_some()){
            ctx.request_repaint_after(Duration::from_millis(18));
        }
        self.keys(ctx);
        self.paint(ctx);
    }
}
impl Files{
    fn sidebar(&mut self,ctx:&Context,side:Color32){
        SidePanel::left("places").default_width(234.).width_range(170. ..=320.).frame(egui::Frame::new().fill(side).inner_margin(9)).show(ctx,|ui|{
            let tab=&mut self.tabs[self.active];
            let mut go=None;
            if place(ui,"Home","\u{e80f}",tab.home()&&self.extra.page.is_none(),None){go=Some(PathBuf::new());}
            let h=(ui.available_height()-104.).max(70.);
            ScrollArea::vertical().max_height(h).auto_shrink([false,false]).show(ui,|ui|{
                if self.prefs.shelf{self.space.shelf_ui(ui,tab,&mut self.work,self.extra.page.is_none());}
                if self.prefs.tree{
                    section(ui,"Folder tree",|ui|{
                        for drive in &self.drives{if let Some(p)=self.space.branch(ui,&drive.path,0){go=Some(p);}}
                    });
                }
                section(ui,"Pinned",|ui|{
                    let mut seen=BTreeSet::new();
                    let mut remove=None;
                    for (path,own) in self.pins.iter().map(|p|(p,true)).chain(self.extra.locations.pins.iter().filter(|_|self.prefs.explorer).map(|p|(p,false))){
                        if !path.is_absolute()||!seen.insert(path.to_string_lossy().to_lowercase()){continue;}
                        ui.horizontal(|ui|{
                            let w=(ui.available_width()-if own{35.}else{0.}).max(65.);
                            ui.allocate_ui_with_layout(vec2(w,31.),Layout::top_down(Align::Min),|ui|{
                                if place(ui,&title(path),"",tab.path==*path,Some((path,&self.prefs,&mut self.thumbs,&mut self.icons))){go=Some(path.clone());}
                            });
                            if own&&tool(ui,"\u{e77a}","Unpin in Orbit",false,true){remove=Some(path.clone());}
                        });
                    }
                    if let Some(p)=remove{self.pins.retain(|x|*x!=p);if let Err(e)=walk::save_pins(&self.pins){self.message=e;}}
                    for p in &self.places{
                        if p.name=="OneDrive"||!seen.insert(p.path.to_string_lossy().to_lowercase()){continue;}
                        if place(ui,&p.name,p.icon,tab.path==p.path,Some((&p.path,&self.prefs,&mut self.thumbs,&mut self.icons))){go=Some(p.path.clone());}
                    }
                });
                section(ui,"Drives",|ui|{
                    for d in &self.drives{
                        if place(ui,&d.label,"\u{eda2}",tab.path==d.path,None){go=Some(d.path.clone());}
                        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),5.),Sense::hover());
                        meter(ui,Rect::from_min_max(r.min+vec2(38.,0.),r.max-vec2(9.,2.)),d);
                    }
                });
                if !self.extra.locations.linux.is_empty()||!self.extra.locations.cloud.is_empty()||self.places.iter().any(|p|p.name=="OneDrive"){
                section(ui,"Cloud and Linux",|ui|{
                    let mut cloud=self.extra.locations.cloud.clone();
                    for p in &self.places{if p.name=="OneDrive"&&!cloud.contains(&p.path){cloud.push(p.path.clone());}}
                    for path in cloud{
                        if place(ui,&title(&path),"\u{e753}",tab.path==path,None){go=Some(path);}
                    }
                    for name in &self.extra.locations.linux{
                        let path=PathBuf::from(format!(r"\\wsl.localhost\{name}\"));
                        if place(ui,&format!("WSL · {name}"),"\u{e756}",tab.path==path,None){go=Some(path);}
                    }
                });
                }
                section(ui,"Network",|ui|{
                    if place(ui,"Network","\u{e968}",self.extra.page==Some(8),None){self.extra.open(8);}
                });
                section(ui,"Tags",|ui|{
                    for (i,(label,c)) in TAGS.iter().enumerate(){
                        if ui.selectable_label(self.extra.page==Some(i),RichText::new(format!("\u{e8ec}    {label}")).color(*c)).clicked(){self.extra.open(i);}
                    }
                });
            });
            if let Some(p)=go{self.extra.page=None;tab.go(p);}
            ui.separator();
            if place(ui,"Recycle Bin","\u{e74d}",self.extra.page==Some(7),None){self.extra.open(7);}
            ui.separator();
            if place(ui,"Settings","\u{e713}",self.settings,None){self.settings=true;}
        });

    }
    fn paint(&mut self,ctx:&Context){
        let tint=TAGS[self.prefs.accent.min(6)].1;
        let gray=self.prefs.dark.saturating_add(7);
        let mix=|x:u8|if self.prefs.tinted{((gray as u16*95+x as u16*5)/100) as u8}else{gray};
        let side=self.prefs.color(Color32::from_rgb(mix(tint.r()),mix(tint.g()),mix(tint.b())),self.glass_ok);
        let surface=self.prefs.color(Color32::from_gray(self.prefs.dark),self.glass_ok);
        TopBottomPanel::top("navigation").frame(egui::Frame::new().fill(side).inner_margin(7)).show(ctx,|ui|{
            ui.horizontal(|ui|{
                self.window_bar(ui);
                let mut add=false;
                let mut select=None;
                let mut close=None;
                ScrollArea::horizontal().max_width((ui.available_width()-190.).max(100.)).id_salt("tabs").show(ui,|ui|{
                    ui.horizontal(|ui|{
                        for (index,t) in self.tabs.iter().enumerate(){
                            let (r,_)=ui.allocate_exact_size(vec2(204.,34.),Sense::hover());
                            let res=ui.interact(Rect::from_min_max(r.min,r.max-vec2(28.,0.)),ui.id().with(("tab",index)),Sense::click());
                            if self.active==index||res.hovered()||self.other==Some(index){
                                ui.painter().rect_filled(r,CornerRadius::same(8),if self.active==index{TILE}else{EDGE});
                            }
                            let center=r.left_center()+vec2(18.,0.);
                            if self.active==index&&self.extra.page==Some(7){glyph(ui,center,"\u{e74d}",15.,ACCENT);}
                            else if t.home(){glyph(ui,center,"\u{e80f}",15.,ACCENT);}
                            else{self.thumbs.item(ui,&self.prefs,&mut self.icons,&t.path,"Folder",center,18.);}

                            let tab_title=match self.extra.page.filter(|_|index==self.active){Some(7)=>"Recycle Bin".into(),Some(8)=>"Network".into(),Some(i)=>TAGS[i].0.into(),None=>title(&t.path)};
                            text(ui,r.left_center()+vec2(34.,0.),&tab_title,14.,INK,137.);
                            let x=r.right_center()-vec2(15.,0.);
                            let quit=ui.interact(Rect::from_center_size(x,Vec2::splat(24.)),ui.id().with(("close",index)),Sense::click());
                            glyph(ui,x,"\u{e711}",10.,if quit.hovered(){Color32::WHITE}else{MUTED});
                            if res.clicked(){select=Some(index);}
                            if quit.clicked()||res.middle_clicked(){close=Some(index);}
                        }
                        add=tool(ui,"\u{e710}","New tab   Ctrl+T",false,true);
                    });
                });
                Self::controls(ui);
                if add||select.is_some()||close.is_some(){self.extra.page=None;}
                if add{self.add(PathBuf::new());}
                if let Some(i)=select{self.select(i);}
                if let Some(i)=close{self.close(i);}
            });
            ui.add_space(6.);
            if self.extra.page.is_none(){self.tabs[self.active].navigate(ui);}else{
                ui.horizontal(|ui|{
                    if tool(ui,"\u{e72b}","Back to folder",false,true){self.extra.page=None;}
                    if let Some(i)=self.extra.page{
                        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),32.),Sense::hover());
                        ui.painter().rect_filled(r,16,SURFACE);
                        glyph(ui,r.left_center()+vec2(20.,0.),"\u{e80f}",14.,MUTED);
                        glyph(ui,r.left_center()+vec2(43.,0.),"\u{e76c}",10.,MUTED);
                        text(ui,r.left_center()+vec2(59.,0.),match i{7=>"Recycle Bin",8=>"Network",_=>TAGS[i].0},14.,INK,r.width()-72.);
                    }
                });
            }
            ui.add_space(3.);
        });
        if !self.extra.hide_side{
            self.sidebar(ctx,side);
        }
        if !self.message.is_empty()||(self.extra.page.is_none()&&!self.tabs[self.active].home()){
        TopBottomPanel::top("actions").frame(egui::Frame::new().fill(surface).inner_margin(7)).show(ctx,|ui|{
            if self.extra.page.is_none()&&!self.tabs[self.active].home(){self.toolbar(ui);}
            if !self.message.is_empty(){
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Dismiss").clicked(){self.message.clear();}
                    ui.colored_label(RED,&self.message);
                });
            }
        });
        }
        if self.extra.page.is_none()&&self.other.is_none()&&self.preview&&!self.tabs[self.active].home(){
            if self.prefs.bottom{
                TopBottomPanel::bottom("bottom preview").resizable(true).default_height(215.).height_range(110. ..=380.).show(ctx,|ui|{
                    ScrollArea::vertical().id_salt("preview bottom").show(ui,|ui|self.inspect(ui));
                });
            }else{
                SidePanel::right("inspect").frame(egui::Frame::new().fill(side)).default_width(250.).width_range(185. ..=390.).show(ctx,|ui|self.inspect(ui));
            }
        }
        CentralPanel::default().frame(egui::Frame::new().fill(surface).inner_margin(8)).show(ctx,|ui|{
            if self.extra.page.is_some(){self.extra.page_ui(ui,&mut self.prefs,&mut self.tabs[self.active]);return;}
            if let Some(other)=self.other{
                let (left,right)=(self.active.min(other),self.active.max(other));
                ui.spacing_mut().item_spacing.x=12.;
                if self.space.horizontal{
                    let size=vec2(ui.available_width(),(ui.available_height()-10.)*0.5);
                    for i in [left,right]{ui.allocate_ui(size,|ui|{ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));self.pane(ui,i);});}
                }else{ui.columns(2,|cols|{self.pane(&mut cols[0],left);self.pane(&mut cols[1],right);});}
            }else{self.pane(ui,self.active);}
        });
        if let Some(p)=&mut self.extra.props{
            let (close,changed)=p.show(ctx,&mut self.prefs,&mut self.thumbs,&mut self.icons);
            if changed{for t in &mut self.tabs{t.stream=remote::Stream::default();t.load();}}
            if close{self.extra.props=None;}
        }
        if self.settings{
            let dialog=Modal::new(Id::new("settings")).show(ctx,|ui|{
                let w=(ctx.screen_rect().width()-80.).clamp(460.,1050.);
                let h=(ctx.screen_rect().height()-135.).clamp(235.,660.);
                ui.set_width(w);
                ui.add_space(8.);
                let pages=["General","Appearance","Tabs","Files","Context menu","Keyboard and mouse","Search","Personalized icons","About"];
                let terms=["preview shelf tree explorer quick access windows locations","glass transparency opacity accent background brightness colour color tint compact density theme graphite slate midnight sidebar","startup restore split session","extensions hidden thumbnails adaptive layout size details list cards grid photos columns","compression conversion zip","click keyboard shortcuts properties","subfolders delay filter","custom icons reset","version github"];
                let q=self.extra.search.trim().to_lowercase();
                let hits:Vec<_>=(0..pages.len()).filter(|&i|{let keywords=format!("{} {}",pages[i],terms[i]).to_lowercase();q.split_whitespace().all(|word|keywords.contains(word))}).collect();
                if !hits.contains(&self.extra.options){if let Some(i)=hits.first(){self.extra.options=*i;}}
                ui.horizontal(|ui|{
                    ui.add_space(7.);ui.label(RichText::new("Settings").size(21.).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                        if ui.button("Done").clicked(){self.settings=false;}
                    });
                });
                ui.separator();
                ui.add_space(8.);
                let (r,_)=ui.allocate_exact_size(vec2(w,h-68.),Sense::hover());
                let mut nav=ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min,pos2(r.left()+182.,r.bottom()))).layout(Layout::top_down(Align::Min)));
                nav.add(TextEdit::singleline(&mut self.extra.search).hint_text("Search settings").desired_width(166.));
                nav.add_space(12.);
                ScrollArea::vertical().id_salt("categories").show(&mut nav,|ui|{
                    for &i in &hits{
                        let icon=["\u{e713}","\u{e790}","\u{e8a5}","\u{e8b7}","\u{e700}","\u{e765}","\u{e721}","\u{eb9f}","\u{e946}"][i];
                        if place(ui,pages[i],icon,self.extra.options==i,None){self.extra.options=i;}
                    }
                });
                let mut content=ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(r.min+vec2(204.,0.),r.max)).layout(Layout::top_down(Align::Min)));
                if hits.is_empty(){content.heading("No settings found");if content.button("Clear search").clicked(){self.extra.search.clear();}return;}
                content.label(RichText::new(pages[self.extra.options]).size(20.).strong());
                content.weak(["Choose what you see when browsing.","Changes appear immediately in this window.","Choose how Files starts.","Choose a layout and control which items appear.","Choose actions for the right-click menu.","Set how items open and review shortcuts.","Adjust recursive search as you type.","Manage icons for individual items and file types.","Application information"][self.extra.options]);
                content.add_space(10.);
                ScrollArea::vertical().auto_shrink([false,false]).id_salt(("options",self.extra.options)).show(&mut content,|ui|{
                    egui::Frame::new().fill(SIDEBAR).corner_radius(10).inner_margin(6).show(ui,|ui|{
                        ui.set_width((w-256.).max(182.));
                        ui.spacing_mut().item_spacing.y=7.;
                        if self.prefs.panel(ui,self.glass_ok,&mut self.preview,self.extra.options){self.thumbs=Thumbs::default();}
                        if self.extra.options==0&&ui.button("Refresh Windows locations").clicked(){self.extra.loading=Some(worker(integrations::locations));}
                    });
                });
            });
            if dialog.should_close(){self.settings=false;}
        }
        self.prefs.preview=self.preview;
        if self.prefs.restore {
            self.prefs.folders=self.tabs.iter().take(24).map(|t|t.path.clone()).collect();
            self.prefs.active=self.active;
            self.prefs.split=self.other;
        }else{
            self.prefs.folders.clear();self.prefs.active=0;self.prefs.split=None;
        }
        if self.prefs!=self.saved && !ctx.input(|i|i.pointer.any_down()){
            if let Err(e)=self.prefs.save(){self.message=e;}else{self.saved=self.prefs.clone();}
            ctx.request_repaint();
        }
        if let Some(p)=&mut self.prompt{
            let (mut apply,mut cancel)=(false,false);
            Modal::new(Id::new("confirm")).show(ctx,|ui|{
                ui.set_width(385.);
                ui.heading(p.action);
                if p.action=="Recycle"{
                    ui.label(format!("Move {} selected item(s) and their contents to the Recycle Bin?",p.paths.len()));
                    for path in p.paths.iter().take(4){ui.weak(path.display().to_string());}
                }else{
                    ui.weak(p.paths[0].display().to_string());
                    let name=ui.add(TextEdit::singleline(&mut p.name).desired_width(f32::INFINITY));
                    if !name.has_focus(){name.request_focus();}
                    apply=ui.input(|i|i.key_pressed(Key::Enter));
                }
                ui.horizontal(|ui|{
                    cancel=ui.button("Cancel").clicked();
                    apply|=ui.add_enabled(self.work.is_none(),Button::new(p.action).fill(SELECT)).clicked();
                });
            });
            if cancel||ctx.input(|i|i.key_pressed(Key::Escape)){self.prompt=None;}
            else if apply&&self.work.is_none(){
                let prompt=self.prompt.take().unwrap();
                if prompt.action=="Rename"{self.renamed=Some((prompt.paths[0].clone(),prompt.paths[0].with_file_name(prompt.name.trim())));}
                self.work=Some(worker(move||prompt.apply()));
            }
        }
    }
}
