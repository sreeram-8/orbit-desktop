use super::*;
use std::collections::{HashMap,VecDeque};

#[derive(Default)]
pub struct Thumbs {
    shell_jobs:Vec<(PathBuf,Option<Job<TextureHandle>>)>,
    native:HashMap<PathBuf,Option<TextureHandle>>,
    native_order:VecDeque<PathBuf>,
    ready:HashMap<PathBuf,Option<TextureHandle>>,
    order:VecDeque<PathBuf>,
    inflight:Vec<(PathBuf,Option<Job<ColorImage>>)>,
}

fn decode(path:PathBuf)->Result<ColorImage,String>{
    if fs::metadata(&path).map_err(|e|e.to_string())?.len()>32*1024*1024{
        return Err("Image exceeds 32 MB".into());
    }
    let mut reader=image::ImageReader::open(path).map_err(|e|e.to_string())?;
    let mut limits=image::Limits::default();
    limits.max_alloc=Some(128*1024*1024);
    limits.max_image_height=Some(10000);
    limits.max_image_width=Some(10000);
    reader.limits(limits);
    let pic=reader.decode().map_err(|e|e.to_string())?.thumbnail(256,256).into_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied([pic.width() as usize,pic.height() as usize],pic.as_raw()))
}

impl Thumbs {
    pub fn update(&mut self,ctx:&Context){
        for i in (0..self.shell_jobs.len()).rev(){
            if let Some(done)=poll(&mut self.shell_jobs[i].1){
                let (path,_)=self.shell_jobs.swap_remove(i);
                if self.native_order.len()>=256{
                    if let Some(key)=self.native_order.pop_front(){self.native.remove(&key);}
                }
                self.native_order.push_back(path.clone());
                self.native.insert(path,done.ok());
            }
        }
        if !self.shell_jobs.is_empty(){ctx.request_repaint_after(Duration::from_millis(35));}
        for i in (0..self.inflight.len()).rev(){
            if let Some(done)=poll(&mut self.inflight[i].1){
                let (path,_)=self.inflight.swap_remove(i);
                let tex=done.ok().map(|img|ctx.load_texture("file thumbnail",img,TextureOptions::LINEAR));
                if self.order.len()>=256{
                    if let Some(key)=self.order.pop_front(){self.ready.remove(&key);}
                }
                self.order.push_back(path.clone());
                self.ready.insert(path,tex);
            }
        }
        if !self.inflight.is_empty(){ctx.request_repaint_after(Duration::from_millis(35));}
    }
    pub fn draw(&mut self,ui:&Ui,prefs:&Preferences,icons:&mut Icons,e:&Entry,at:Pos2,size:f32){
        self.item(ui,prefs,icons,&e.path,&e.kind,at,size)
    }
    pub fn item(&mut self,ui:&Ui,prefs:&Preferences,icons:&mut Icons,file:&PathBuf,kind:&str,at:Pos2,size:f32){
        if workspace::remote(file)&&!prefs.custom.contains_key(file)&&!prefs.types.contains_key(kind){
            shell(ui,icons,kind,None,at,size);return;
        }
        let source=prefs.custom.get(file).or_else(||prefs.types.get(kind)).or_else(||{
            (prefs.thumbnails && size>32. && matches!(kind,"PNG"|"JPG"|"JPEG"|"WEBP"|"ICO"|"GIF"|"BMP")).then_some(file)
        });
        if let Some(path)=source{
            if let Some(value)=self.ready.get(path){
                if let Some(tex)=value{
                    let dims=tex.size_vec2();
                    let display=dims*(size/dims.x.max(dims.y));
                    egui::Image::new(tex).corner_radius((size*0.14).min(18.) as u8).paint_at(ui,Rect::from_center_size(at,display));
                    return;
                }
            }else if self.inflight.len()<2&&!self.inflight.iter().any(|(p,_)|p==path){
                let input=path.clone();
                self.inflight.push((path.clone(),Some(worker(move||decode(input)))));
                ui.ctx().request_repaint_after(Duration::from_millis(35));
            }
        }
        if size>=40.||matches!(kind,"Folder"|"LNK"|"EXE"|"ICO"|"URL"|"HTML"|"HTM"){
            if let Some(value)=self.native.get(file){
                if let Some(tex)=value{
                    egui::Image::new(tex).corner_radius((size*0.14).min(18.) as u8).paint_at(ui,Rect::from_center_size(at,Vec2::splat(size)));
                    return;
                }
            }else if self.shell_jobs.len()<4&&!self.shell_jobs.iter().any(|(p,_)|p==file){
                let ctx=ui.ctx().clone();
                let path=file.clone();
                self.shell_jobs.push((file.clone(),Some(worker(move||
                    crate::icon::file_art(&ctx,&path).ok_or_else(||"No Windows icon".into())
                ))));
                ui.ctx().request_repaint_after(Duration::from_millis(35));
            }
        }
        shell(ui,icons,kind,None,at,size);
    }
}
