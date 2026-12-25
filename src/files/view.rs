use super::*;

pub const SURFACE:Color32=Color32::from_rgb(21,24,30);
pub const SIDEBAR:Color32=Color32::from_rgb(25,29,36);
pub const TILE:Color32=Color32::from_rgb(34,39,48);
pub const EDGE:Color32=Color32::from_rgb(49,55,65);
pub const ACCENT:Color32=Color32::from_rgb(100,201,255);
pub const SELECT:Color32=Color32::from_rgb(35,61,80);
pub const INK:Color32=Color32::from_rgb(230,234,240);

pub fn setup(ctx:&Context){
    let mut fonts=FontDefinitions::default();
    let root=PathBuf::from(env::var_os("WINDIR").unwrap_or_else(||"C:\\Windows".into())).join("Fonts");
    for (name,file) in [("Interface","segoeui.ttf"),("Symbols","segmdl2.ttf")] {
        if let Ok(data)=fs::read(root.join(file)) {
            fonts.font_data.insert(name.into(),FontData::from_owned(data).into());
            let list=fonts.families.get_mut(&FontFamily::Proportional).unwrap();
            if name=="Interface" {list.insert(0,name.into());} else {list.push(name.into());}
        }
    }
    ctx.set_fonts(fonts);
    ctx.style_mut(|s|{
        s.visuals.panel_fill=SURFACE;
        s.visuals.extreme_bg_color=SURFACE;
        s.visuals.selection.bg_fill=SELECT;
        s.visuals.widgets.noninteractive.bg_stroke=Stroke::new(1.,EDGE);
        s.visuals.widgets.inactive.weak_bg_fill=TILE;
        s.spacing.item_spacing=vec2(4.,3.);
        s.spacing.button_padding=vec2(8.,5.);
        s.text_styles.insert(TextStyle::Body,FontId::proportional(14.));
    });
}
pub fn text(ui:&Ui,p:Pos2,s:&str,sz:f32,color:Color32,width:f32){
    if width<=1. {return;}
    let clip=Rect::from_min_size(p-vec2(0.,sz),vec2(width,sz*2.)).intersect(ui.clip_rect());
    ui.painter().with_clip_rect(clip).text(p,Align2::LEFT_CENTER,s,FontId::proportional(sz),color);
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
pub fn place(ui:&mut Ui,name:&str,icon:&str,active:bool)->bool{
    let (r,res)=ui.allocate_exact_size(vec2(ui.available_width(),31.),Sense::click());
    if active||res.hovered(){ui.painter().rect_filled(r,7,if active{SELECT}else{TILE});}
    if active{ui.painter().rect_filled(Rect::from_center_size(r.left_center()+vec2(1.,0.),vec2(3.,16.)),2,ACCENT);}
    glyph(ui,r.left_center()+vec2(20.,0.),icon,15.,ACCENT);
    text(ui,r.left_center()+vec2(38.,0.),name,14.,INK,r.width()-41.);
    res.clicked()
}
pub fn meter(ui:&Ui,r:Rect,d:&Drive){
    if d.total==0{return;}
    let pct=1.-d.free as f32/d.total as f32;
    ui.painter().rect_filled(r,3,EDGE);
    ui.painter().rect_filled(Rect::from_min_size(r.min,vec2(r.width()*pct,r.height())),3,if pct>0.9{RED}else{ACCENT});
}
pub fn home(ui:&mut Ui,places:&[Place],drives:&[Drive])->Option<PathBuf>{
    let mut go=None;
    ScrollArea::vertical().show(ui,|ui|{
        egui::Frame::new().inner_margin(18).show(ui,|ui|{
            ui.label(RichText::new("Quick access").size(18.).strong());
            ui.add_space(10.);
            let cols=((ui.available_width()/147.) as usize).clamp(1,5);
            let width=(ui.available_width()-10.*(cols-1) as f32)/cols as f32;
            ui.spacing_mut().item_spacing=vec2(10.,10.);
            for row in places.chunks(cols){
                ui.horizontal(|ui|{
                    for place in row {
                        let (r,res)=ui.allocate_exact_size(vec2(width,85.),Sense::click());
                        ui.painter().rect_filled(r,10,if res.hovered(){SELECT}else{TILE});
                        glyph(ui,r.min+vec2(26.,25.),place.icon,23.,ACCENT);
                        text(ui,r.min+vec2(15.,61.),&place.name,14.,INK,width-22.);
                        if res.on_hover_text(place.path.display().to_string()).clicked(){go=Some(place.path.clone());}
                    }
                });
            }
            ui.add_space(13.);
            ui.label(RichText::new("Drives").size(18.).strong());
            for drive in drives {
                let (r,res)=ui.allocate_exact_size(vec2(ui.available_width().min(370.),83.),Sense::click());
                ui.painter().rect_filled(r,10,if res.hovered(){SELECT}else{TILE});
                glyph(ui,r.min+vec2(27.,39.),"\u{eda2}",22.,DIM);
                text(ui,r.min+vec2(52.,21.),&format!("Local drive  ({})",drive.path.display()),14.,INK,r.width()-60.);
                meter(ui,Rect::from_min_size(r.min+vec2(52.,40.),vec2(r.width()-74.,5.)),drive);
                if drive.total>0 {text(ui,r.min+vec2(52.,62.),&format!("{} free of {}",bytes(drive.free),bytes(drive.total)),12.,MUTED,r.width()-60.);}
                if res.clicked(){go=Some(drive.path.clone());}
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
