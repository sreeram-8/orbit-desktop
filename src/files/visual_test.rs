//! Rasterize the actual egui primitives on a headless Windows builder.
use super::*;
use std::collections::HashMap;
#[test]
fn files_preview(){
    let ctx=Context::default();
    let mut app=Files::new(&ctx);
    app.prefs=Preferences::default();app.saved=app.prefs.clone();
    app.places.clear();app.pins.clear();app.drives.clear();
    app.extra=Extras::default();
    app.tabs=vec![Tab::default()];app.active=0;app.other=None;
    for (name,icon) in [("Desktop","\u{e7f4}"),("Downloads","\u{e896}"),("Documents","\u{e8a5}"),("Pictures","\u{eb9f}"),("Music","\u{e8d6}"),("Videos","\u{e714}")]{
        app.places.push(Place{name:name.into(),icon,path:PathBuf::from(r"C:\Sample").join(name)});
    }
    app.drives.push(Drive{path:r"C:\".into(),label:"Windows (C:)".into(),free:143<<30,total:512<<30});
    app.extra.sample_bin();
    ctx.style_mut(|s|s.visuals.hyperlink_color=ACCENT);
    let mut atlas=HashMap::<TextureId,ColorImage>::new();
    fs::create_dir_all("previews").unwrap();
    for name in ["bin","home","settings","appearance","layouts","properties","folder"]{
        if name=="home"{app.extra.page=None;}
        if name=="settings"{app.settings=true;}
        if name=="appearance"{app.extra.options=1;}
        if name=="layouts"{app.extra.options=3;}
        if name=="properties"{
            app.settings=false;
            let dir=std::env::current_dir().unwrap().join("previews");
            app.extra.props=Some(Properties::new(dir));
        }
        if name=="folder"{
            app.extra.props=None;app.prefs.layout=Mode::Cards;
            let tab=&mut app.tabs[0];
            tab.path=PathBuf::from(r"C:\Sample\Documents");
            for name in ["Design","Invoices","Projects","Research","Screenshots","Presentation.pdf","Readme.txt","Notes.md","Budget.xlsx","Portfolio.zip","First draft.docx","References.pdf"]{
                let path=tab.path.join(name);
                let kind=path.extension().map(|s|s.to_string_lossy().to_uppercase()).unwrap_or("Folder".into());
                tab.entries.push(Entry{path,folded:name.to_lowercase(),name:name.into(),folder:kind=="Folder",kind,date:Some(std::time::SystemTime::now()),hidden:false,size:20836});
            }
            tab.filter();tab.selected.insert(2);
        }
        for pass in 0..5{
            let output=ctx.run(RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(1220.,780.))),..Default::default()},|ctx|app.paint(ctx));
            for (id,d) in output.textures_delta.set{
                let pix=match d.image{
                    ImageData::Color(c)=>(*c).clone(),
                    ImageData::Font(f)=>ColorImage{size:f.size,pixels:f.srgba_pixels(None).collect()},
                };
                if let Some([x,y])=d.pos{
                    let target=atlas.get_mut(&id).unwrap();
                    for row in 0..pix.height(){
                        let a=(row+y)*target.width()+x;
                        target.pixels[a..a+pix.width()].copy_from_slice(&pix.pixels[row*pix.width()..(row+1)*pix.width()]);
                    }
                }else{atlas.insert(id,pix);}
            }
            if pass!=4{std::thread::sleep(Duration::from_millis(65));continue;}
            let mut canvas=image::RgbImage::new(1220,780);
            for item in ctx.tessellate(output.shapes,output.pixels_per_point){
                let egui::epaint::Primitive::Mesh(m)=item.primitive else{continue;};
                let Some(tex)=atlas.get(&m.texture_id) else{continue;};
                for tri in m.indices.chunks_exact(3){
                    let [a,b,c]=[tri[0],tri[1],tri[2]].map(|i|m.vertices[i as usize]);
                    let r=Rect::from_two_pos(a.pos,b.pos).union(Rect::from_two_pos(b.pos,c.pos)).intersect(item.clip_rect);
                    let cross=|u:Vec2,v:Vec2|u.x*v.y-u.y*v.x;
                    let u=b.pos-a.pos;let v=c.pos-a.pos;let area=cross(u,v);
                    if area.abs()<0.0001{continue;}
                    for y in r.top() as u32..(r.bottom().ceil() as u32).min(780){
                        for x in r.left() as u32..(r.right().ceil() as u32).min(1220){
                            let p=pos2(x as f32+0.5,y as f32+0.5)-a.pos;
                            let j=cross(p,v)/area;let k=cross(u,p)/area;let i=1.-j-k;
                            if i.min(j).min(k)< -0.0001{continue;}
                            let uv=a.uv+(b.uv-a.uv)*j+(c.uv-a.uv)*k;
                            let t=tex[(((uv.x*tex.width() as f32) as usize).min(tex.width()-1),((uv.y*tex.height() as f32) as usize).min(tex.height()-1))];
                            let col=|n:usize|(a.color[n] as f32*i+b.color[n] as f32*j+c.color[n] as f32*k)*t[n] as f32/255.;
                            let out=canvas.get_pixel_mut(x,y);
                            for n in 0..3{out[n]=(col(n)+out[n] as f32*(1.-col(3)/255.)) as u8;}
                        }
                    }
                }
            }
            canvas.save(format!("previews/{name}.png")).unwrap();
        }
    }
}
