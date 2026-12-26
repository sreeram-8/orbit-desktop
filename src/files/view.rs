use super::*;

pub const SURFACE:Color32=Color32::from_rgb(25,25,25);
pub const SIDEBAR:Color32=Color32::from_rgb(32,32,32);
pub const TILE:Color32=Color32::from_rgb(45,45,45);
pub const EDGE:Color32=Color32::from_rgb(62,62,62);
pub const ACCENT:Color32=Color32::from_rgb(96,205,255);
pub const SELECT:Color32=Color32::from_rgb(49,69,84);
pub const INK:Color32=Color32::from_rgb(242,242,242);

pub fn setup(ctx:&Context){
    let mut fonts=FontDefinitions::default();
    let root=PathBuf::from(env::var_os("WINDIR").unwrap_or_else(||"C:\\Windows".into())).join("Fonts");
    for (name,file) in [("Interface","segoeui.ttf"),("Fluent","SegoeIcons.ttf"),("Symbols","segmdl2.ttf")] {
        if let Ok(data)=fs::read(root.join(file)) {
            fonts.font_data.insert(name.into(),FontData::from_owned(data).into());
            let list=fonts.families.get_mut(&FontFamily::Proportional).unwrap();
            if name=="Interface" {list.insert(0,name.into());} else {list.push(name.into());}
        }
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|s|{
        s.visuals.panel_fill=SURFACE;
        s.visuals.extreme_bg_color=TILE;
        s.visuals.override_text_color=Some(INK);
        s.visuals.faint_bg_color=SIDEBAR;
        s.visuals.window_fill=SIDEBAR;
        s.visuals.widgets.hovered.weak_bg_fill=EDGE;
        s.visuals.widgets.inactive.bg_fill=TILE;
        s.visuals.selection.bg_fill=SELECT;
        s.visuals.widgets.noninteractive.bg_stroke=Stroke::new(1.,EDGE);
        s.visuals.widgets.inactive.weak_bg_fill=TILE;
        s.spacing.item_spacing=vec2(6.,4.);
        s.spacing.indent=8.;
        s.spacing.interact_size.y=28.;
        s.visuals.window_corner_radius=12.into();
        s.visuals.window_stroke=Stroke::new(1.0_f32,EDGE);
        s.visuals.widgets.inactive.corner_radius=7.into();
        s.visuals.widgets.hovered.corner_radius=7.into();
        s.visuals.widgets.active.corner_radius=7.into();
        s.visuals.widgets.inactive.bg_stroke=Stroke::NONE;
        s.visuals.widgets.hovered.bg_stroke=Stroke::NONE;
        s.text_styles.insert(TextStyle::Button,FontId::proportional(14.));
        s.spacing.button_padding=vec2(8.,5.);
        s.text_styles.insert(TextStyle::Body,FontId::proportional(14.));
    });
}
pub fn text(ui:&Ui,p:Pos2,s:&str,sz:f32,color:Color32,width:f32){
    if width<=1. {return;}
    let mut job=egui::text::LayoutJob::simple(s.to_owned(),FontId::proportional(sz),color,width);
    job.wrap.max_rows=1;job.wrap.break_anywhere=true;job.wrap.overflow_character=Some('…');
    let galley=ui.painter().layout_job(job);
    ui.painter().galley(p-vec2(0.,galley.size().y*0.5),galley,color);
}
pub fn glyph(ui:&Ui,p:Pos2,s:&str,sz:f32,c:Color32){
    ui.painter().text(p,Align2::CENTER_CENTER,s,FontId::proportional(sz),c);
}
pub fn tool(ui:&mut Ui,icon:&str,hint:&str,on:bool,enabled:bool)->bool{
    let (r,response)=ui.allocate_exact_size(vec2(30.,30.),Sense::click());
    if on || (enabled && response.hovered()) {ui.painter().rect_filled(r,7,if on{SELECT}else{EDGE});}
    glyph(ui,r.center(),icon,15.,if !enabled{Color32::from_gray(91)}else if on{ACCENT}else{INK});
    response.on_hover_text(hint).clicked() && enabled
}
pub fn title(path:&Path)->String{
    if path.as_os_str().is_empty() {"Home".into()} else {
        path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
    }
}
pub fn place(ui:&mut Ui,name:&str,icon:&str,active:bool,folder:Option<(&PathBuf,&Preferences,&mut Thumbs,&mut Icons)>)->bool{
    let (r,res)=ui.allocate_exact_size(vec2(ui.available_width(),33.),Sense::click());
    if active||res.hovered(){ui.painter().rect_filled(r,4,if active{Color32::from_gray(55)}else{TILE});}
    if active{ui.painter().rect_filled(Rect::from_center_size(r.left_center()+vec2(1.,0.),vec2(3.,16.)),2,ui.visuals().hyperlink_color);}
    if let Some((path,prefs,thumbs,icons))=folder.filter(|(path,prefs,_,_)|icon.is_empty()||prefs.custom.contains_key(*path)){
        thumbs.item(ui,prefs,icons,path,"Folder",r.left_center()+vec2(20.,0.),20.);
    }else{glyph(ui,r.left_center()+vec2(20.,0.),icon,15.,ui.visuals().hyperlink_color);}
    text(ui,r.left_center()+vec2(38.,0.),name,14.,INK,r.width()-41.);
    res.clicked()
}
pub fn section(ui:&mut Ui,name:&str,body:impl FnOnce(&mut Ui)){
    let id=ui.id().with(("sidebar section",name));
    let mut expanded=ui.data(|d|d.get_temp::<bool>(id)).unwrap_or(true);
    ui.add_space(6.);
    let (r,res)=ui.allocate_exact_size(vec2(ui.available_width(),25.),Sense::click());
    if res.clicked(){expanded=!expanded;ui.data_mut(|d|d.insert_temp(id,expanded));}
    if res.hovered(){ui.painter().rect_filled(r,6,TILE);}
    text(ui,r.left_center()+vec2(10.,0.),name,13.,Color32::from_gray(166),r.width()-40.);
    glyph(ui,r.right_center()-vec2(14.,0.),if expanded{"\u{e70d}"}else{"\u{e76c}"},10.,MUTED);
    if expanded{ui.push_id(id,body);}
}
pub fn meter(ui:&Ui,r:Rect,d:&Drive){
    if d.total==0{return;}
    let pct=1.-d.free as f32/d.total as f32;
    ui.painter().rect_filled(r,3,EDGE);
    ui.painter().rect_filled(Rect::from_min_size(r.min,vec2(r.width()*pct,r.height())),3,if pct>0.9{RED}else{ui.visuals().hyperlink_color});
}
pub type Icons=std::collections::HashMap<String,Option<TextureHandle>>;

pub fn shell(ui:&Ui,cache:&mut Icons,key:&str,real:Option<&Path>,at:Pos2,size:f32){
    if cache.len()>512 {cache.clear();}
    let entry=cache.entry(key.into()).or_insert_with(|| match real{
        Some(path)=>crate::icon::load(ui.ctx(),path),
        None=>crate::icon::by_type(ui.ctx(),key),
    });
    if let Some(tex)=entry {
        ui.painter().image(tex.id(),Rect::from_center_size(at,Vec2::splat(size)),
            Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color32::WHITE);
    }else{icon(ui,at,key);}
}

pub fn home(ui:&mut Ui,places:&[Place],pins:&[PathBuf],drives:&[Drive],prefs:&mut Preferences,thumbs:&mut Thumbs,icons:&mut Icons)->Option<PathBuf>{
    let mut go=None;
    ScrollArea::vertical().show(ui,|ui|{
        egui::Frame::new().inner_margin(12).show(ui,|ui|{
            let section=|ui:&mut Ui,name:&str|{
                let id=ui.id().with(name);
                let mut expanded=ui.data(|d|d.get_temp::<bool>(id)).unwrap_or(true);
                let (r,res)=ui.allocate_exact_size(vec2(ui.available_width(),29.),Sense::click());
                if res.clicked(){expanded=!expanded;ui.data_mut(|d|d.insert_temp(id,expanded));}
                glyph(ui,r.left_center()+vec2(8.,0.),if expanded{"\u{e70d}"}else{"\u{e76c}"},11.,MUTED);
                text(ui,r.left_center()+vec2(25.,0.),name,16.,INK,r.width()-32.);
                expanded
            };
            ui.add_space(6.);
            ui.label(RichText::new("Home").size(26.).strong());
            ui.add_space(14.);
            if section(ui,"Quick access"){
            let cols=((ui.available_width()/224.) as usize).clamp(1,5);
            let width=(ui.available_width()-10.*(cols-1) as f32)/cols as f32;
            ui.spacing_mut().item_spacing=vec2(10.,10.);
            let all:Vec<_>=pins.iter().map(|p|(title(p),p,false))
                .chain(places.iter().map(|p|(p.name.clone(),&p.path,true))).collect();
            for row in all.chunks(cols){
                ui.horizontal(|ui|{
                    for (name,path,special) in row {
                        let (r,res)=ui.allocate_exact_size(vec2(width,78.),Sense::click());
                        ui.painter().rect_filled(r,11,if res.hovered(){EDGE}else{Color32::from_gray(42)});
                        let at=r.left_center();
                        thumbs.item(ui,prefs,icons,path,"Folder",at+vec2(33.,0.),44.);
                        if !*special{glyph(ui,r.right_center()-vec2(12.,-10.),"\u{e718}",11.,MUTED);}
                        res.context_menu(|ui|{
                            if ui.button("Choose icon…").clicked(){
                                if prefs.choose(path,None){*thumbs=Thumbs::default();}
                                ui.close_menu();
                            }
                            if prefs.custom.contains_key(*path)&&ui.button("Restore Windows icon").clicked(){
                                prefs.custom.remove(*path);ui.close_menu();
                            }
                        });
                        text(ui,at+vec2(65.,-10.),name,14.,INK,width-83.);
                        let location=path.parent().map(title).unwrap_or_default();
                        text(ui,at+vec2(65.,11.),&location,12.,MUTED,width-83.);
                        if res.on_hover_text(path.display().to_string()).clicked(){go=Some(path.to_path_buf());}
                    }
                });
            }
            ui.add_space(12.);ui.separator();ui.add_space(8.);
            }
            if section(ui,"Devices and drives"){
            ui.horizontal_wrapped(|ui|{for drive in drives {
                let (r,res)=ui.allocate_exact_size(vec2(316.,84.),Sense::click());
                ui.painter().rect_filled(r,11,if res.hovered(){EDGE}else{Color32::from_gray(42)});
                shell(ui,icons,&format!("drive:{}",drive.path.display()),Some(&drive.path),r.left_center()+vec2(27.,0.),40.);

                text(ui,r.min+vec2(56.,19.),&drive.label,14.,INK,r.width()-60.);
                meter(ui,Rect::from_min_size(r.min+vec2(56.,38.),vec2(r.width()-76.,9.)),drive);
                if drive.total>0 {text(ui,r.min+vec2(56.,62.),&format!("{} free of {}",bytes(drive.free),bytes(drive.total)),13.,MUTED,r.width()-60.);}
                if res.clicked(){go=Some(drive.path.clone());}
            }});
            }
        });
    });
    go
}
pub fn icon(ui:&Ui,at:Pos2,kind:&str){
    let (symbol,color)=match kind{
        "Folder"=>("\u{e8b7}",Color32::from_rgb(255,203,94)),
        "PNG"|"JPG"|"JPEG"|"WEBP"|"GIF"|"BMP"=>("\u{eb9f}",MINT),
        "MP3"|"WAV"|"FLAC"=>("\u{e8d6}",LILAC),
        "MP4"|"MOV"|"MKV"=>("\u{e714}",LILAC),
        "ZIP"|"7Z"|"RAR"=>("\u{f012}",Color32::from_rgb(255,172,114)),
        "PDF"=>("\u{ea90}",RED),
        "RS"|"HTML"|"JS"|"PY"|"JSON"=>("\u{e943}",ACCENT),
        _=>("\u{e8a5}",DIM)
    };
    glyph(ui,at,symbol,16.,color);
}
const DIM:Color32=Color32::from_rgb(190,202,216);
const LILAC:Color32=Color32::from_rgb(188,159,250);
