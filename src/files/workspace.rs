use super::*;
use std::collections::HashMap;

pub fn remote(p:&Path)->bool{
    matches!(p.components().next(),Some(std::path::Component::Prefix(x)) if matches!(x.kind(),std::path::Prefix::UNC(..)|std::path::Prefix::VerbatimUNC(..)))
}

#[derive(Default)]
pub struct Workspace{
    pub shelf:Vec<PathBuf>,pub moving:Vec<PathBuf>,pub compact:bool,pub horizontal:bool,
    pub caption:String,tree:HashMap<PathBuf,Branch>,old_size:Option<Vec2>,maximized:bool,
}
struct Branch{job:Option<Job<Vec<PathBuf>>>,children:Vec<PathBuf>,error:String}
impl Workspace{
    pub fn collect(&mut self,paths:Vec<PathBuf>){
        for path in paths{if path.is_absolute()&&!self.shelf.contains(&path){self.shelf.push(path);}}
    }
    pub fn branch(&mut self,ui:&mut Ui,path:&Path,depth:usize)->Option<PathBuf>{
        let mut go=None;
        let header=egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(),ui.id().with(path),false);
        header.show_header(ui,|ui|{
            if ui.add(Label::new(title(path)).truncate().sense(Sense::click())).on_hover_text(path.display().to_string()).clicked(){go=Some(path.to_owned());}
        }).body(|ui|{
            if depth>=12{ui.weak("Open to explore further");return;}
            let node=self.tree.entry(path.to_owned()).or_insert_with(||{
                let dir=path.to_owned();
                Branch{children:vec![],error:String::new(),job:Some(worker(move||{
                    let mut dirs:Vec<_>=fs::read_dir(dir).map_err(|e|e.to_string())?.flatten()
                        .filter(|e|e.file_type().is_ok_and(|t|t.is_dir())).map(|e|e.path()).collect();
                    dirs.sort();Ok(dirs)
                }))}
            });
            if let Some(res)=poll(&mut node.job){match res{Ok(v)=>node.children=v,Err(e)=>node.error=e}}
            if node.job.is_some(){ui.spinner();ui.ctx().request_repaint_after(Duration::from_millis(70));return;}
            if !node.error.is_empty(){ui.weak(&node.error);}
            let dirs=node.children.clone();
            for dir in dirs{if let Some(p)=self.branch(ui,&dir,depth+1){go=Some(p);}}
        });
        go
    }
    pub fn shelf_ui(&mut self,ui:&mut Ui,tab:&Tab,work:&mut Option<Job<()>>,can_paste:bool){
        let hint="Drop files from Orbit or Windows, or press Ctrl+Shift+A. Collect items across folders, then copy or move them together.";
        let hover=ui.ctx().input(|i|!i.raw.hovered_files.is_empty())||egui::DragAndDrop::has_any_payload(ui.ctx());
        let area=egui::Frame::new().fill(if hover{SELECT}else{TILE}).corner_radius(9).inner_margin(8).show(ui,|ui|{
            ui.set_min_width((ui.available_width()-1.).max(90.));
            ui.horizontal(|ui|{
                ui.strong(format!("\u{e7b8}   Shelf   {}",self.shelf.len()));
                if ui.add_enabled(!tab.selected.is_empty(),Button::new("+")).on_hover_text("Add selection    Ctrl+Shift+A").clicked(){self.collect(tab.paths());}
            });
            if self.shelf.is_empty(){ui.weak("Drop files here");}else{
                ScrollArea::vertical().id_salt("shelf-items").max_height(112.).show(ui,|ui|{
                    self.shelf.retain(|p|{
                        let mut keep=true;
                        ui.horizontal(|ui|{
                            keep=!ui.small_button("×").on_hover_text("Remove from shelf").clicked();
                            ui.add(Label::new(title(p)).truncate()).on_hover_text(p.display().to_string());
                        });keep
                    });
                });
                ui.horizontal_wrapped(|ui|{
                    for cut in [false,true]{
                        if ui.add_enabled(can_paste&&!tab.home()&&!tab.deep&&tab.scan.is_none()&&work.is_none()&&!self.shelf.is_empty(),Button::new(if cut{"Move here"}else{"Copy here"})).on_hover_text(tab.path.display().to_string()).clicked(){
                            let items=self.shelf.clone();let dest=tab.path.clone();
                            if cut{self.moving=items.clone();}
                            *work=Some(worker(move||transfer(items,dest,cut)));
                        }
                    }
                    if ui.small_button("Clear").clicked(){self.shelf.clear();}
                });
            }
        }).response;
        if let Some(items)=area.dnd_release_payload::<Vec<PathBuf>>(){self.collect((*items).clone());}
        if area.contains_pointer()||ui.ctx().pointer_latest_pos().is_some_and(|p|area.rect.contains(p)){
            self.collect(ui.input(|i|i.raw.dropped_files.iter().filter_map(|f|f.path.clone()).collect()));
        }
        area.on_hover_text(hint);
    }
}

impl Files{
    pub fn window_bar(&mut self,ui:&mut Ui){
        let ctx=ui.ctx().clone();
        let max=ctx.input(|i|i.viewport().maximized.unwrap_or(false));
        if ctx.input(|i|i.key_pressed(Key::F5)){self.space.tree.clear();}
        ui.menu_button("\u{e8a5}  \u{e70d}",|ui|{
            ui.set_min_width(223.);
            ui.spacing_mut().item_spacing.y=6.;
            if ui.button("\u{e78b}    New window                 Ctrl+N").clicked(){
                if let Err(e)=env::current_exe().and_then(|p|Command::new(p).arg("files").arg(&self.tabs[self.active].path).spawn()){self.message=e.to_string();}
                ui.close_menu();
            }
            if ui.button(if self.space.compact{"Exit compact overlay"}else{"Enter compact overlay"}).clicked(){
                let enter=!self.space.compact;
                if enter{
                    self.space.old_size=Some(ctx.screen_rect().size());self.space.maximized=max;
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
                }
                self.space.compact=enter;
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if enter{WindowLevel::AlwaysOnTop}else{WindowLevel::Normal}));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(if enter{vec2(690.,505.)}else{self.space.old_size.unwrap_or(vec2(1210.,760.))}));
                if !enter&&self.space.maximized{ctx.send_viewport_cmd(ViewportCommand::Maximized(true));}
                ui.close_menu();
            }
            ui.menu_button("Split pane",|ui|{
                for (label,horiz) in [("Side by side",false),("Top and bottom",true)]{
                    if ui.button(label).clicked(){self.space.horizontal=horiz;if self.other.is_none(){self.split();}ui.close_menu();}
                }
                if ui.add_enabled(self.other.is_some(),Button::new("Close split")).clicked(){self.split();ui.close_menu();}
            });
            ui.separator();
            let mut visible=!self.extra.hide_side;
            if ui.checkbox(&mut visible,"Sidebar                    Ctrl+B").changed(){self.extra.hide_side=!visible;}
            if ui.checkbox(&mut self.prefs.tree,"Folder tree").changed(){self.extra.hide_side=false;}
            if ui.checkbox(&mut self.prefs.shelf,"Shelf").changed(){self.extra.hide_side=false;}
            for (label,bottom) in [("Preview on the right",false),("Preview at the bottom",true)]{
                let mut enabled=self.preview&&self.prefs.bottom==bottom&&self.other.is_none();
                if ui.checkbox(&mut enabled,label).changed(){self.preview=enabled;self.prefs.bottom=bottom;if enabled{self.other=None;}}
            }
            ui.separator();
            if ui.button("Settings                     Ctrl+,").clicked(){self.settings=true;ui.close_menu();}
        }).response.on_hover_text("Tab actions");
    }
    pub fn controls(ui:&mut Ui){
        let ctx=ui.ctx().clone();
        let max=ctx.input(|i|i.viewport().maximized.unwrap_or(false));
        let (r,res)=ui.allocate_exact_size(vec2((ui.available_width()-115.).max(8.),33.),Sense::click_and_drag());
        if res.drag_started(){ctx.send_viewport_cmd(ViewportCommand::StartDrag);}
        if res.double_clicked(){ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));}
        if r.width()>100.{glyph(ui,r.center(),"\u{e76e}",12.,MUTED);}
        if tool(ui,"\u{e921}","Minimize",false,true){ctx.send_viewport_cmd(ViewportCommand::Minimized(true));}
        if tool(ui,if max{"\u{e923}"}else{"\u{e922}"},if max{"Restore"}else{"Maximize"},false,true){ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));}
        if tool(ui,"\u{e8bb}","Close window",false,true){ctx.send_viewport_cmd(ViewportCommand::Close);}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn shelf_collects_without_duplicates(){
        let mut s=Workspace::default();
        s.collect(vec![r"C:\a\test".into(),r"C:\b\test".into()]);
        s.collect(vec![r"C:\a\test".into()]);
        assert_eq!(s.shelf.len(),2);
        assert!(remote(Path::new(r"\\wsl.localhost\Ubuntu\home")));
        assert!(!remote(&s.shelf[0]));
    }
}
// Borderless windows need explicit resize handles around the client area.
pub fn resize_edges(ctx:&Context){
    use egui::viewport::ResizeDirection::*;
    if ctx.input(|i|i.viewport().maximized.unwrap_or(false)){return;}
    let Some(pos)=ctx.pointer_hover_pos() else{return;};
    let rect=ctx.screen_rect();
    let x=if pos.x<5.{-1}else if pos.x>rect.right()-5.{1}else{0};
    let y=if pos.y<5.{-1}else if pos.y>rect.bottom()-5.{1}else{0};
    let (dir,cursor)=match (x,y){
        (-1,-1)=>(NorthWest,CursorIcon::ResizeNwSe),(1,1)=>(SouthEast,CursorIcon::ResizeNwSe),
        (1,-1)=>(NorthEast,CursorIcon::ResizeNeSw),(-1,1)=>(SouthWest,CursorIcon::ResizeNeSw),
        (-1,0)=>(West,CursorIcon::ResizeHorizontal),(1,0)=>(East,CursorIcon::ResizeHorizontal),
        (0,-1)=>(North,CursorIcon::ResizeVertical),(0,1)=>(South,CursorIcon::ResizeVertical),
        _=>return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i|i.pointer.primary_pressed()){ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));}
}
