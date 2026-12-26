use super::*;
use std::collections::{HashMap,VecDeque};

#[derive(Default)]
pub struct Thumbs {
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
    let pic=reader.decode().map_err(|e|e.to_string())?.thumbnail(120,120).into_rgba8();
    Ok(ColorImage::from_rgba_unmultiplied([pic.width() as usize,pic.height() as usize],pic.as_raw()))
}

impl Thumbs {
    pub fn update(&mut self,ctx:&Context){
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
        let source=prefs.custom.get(file).or_else(||prefs.types.get(kind)).or_else(||{
            (prefs.thumbnails && size>32. && matches!(kind,"PNG"|"JPG"|"JPEG"|"WEBP"|"ICO"|"GIF"|"BMP")).then_some(file)
        });
        if let Some(path)=source{
            if let Some(value)=self.ready.get(path){
                if let Some(tex)=value{
                    let dims=tex.size_vec2();
                    let display=dims*(size/dims.x.max(dims.y));
                    ui.painter().image(tex.id(),Rect::from_center_size(at,display),
                        Rect::from_min_max(Pos2::ZERO,pos2(1.,1.)),Color32::WHITE);
                    return;
                }
            }else if self.inflight.len()<2&&!self.inflight.iter().any(|(p,_)|p==path){
                let input=path.clone();
                self.inflight.push((path.clone(),Some(worker(move||decode(input)))));
                ui.ctx().request_repaint_after(Duration::from_millis(35));
            }
        }
        if matches!(kind,"Folder"|"LNK"|"EXE"|"ICO"){
            shell(ui,icons,&format!("path:{}",file.display()),Some(file),at,size);
        }else{shell(ui,icons,kind,None,at,size);}
    }
}
