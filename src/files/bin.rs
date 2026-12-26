use super::*;
use integrations::{Deleted,recycle};

#[derive(Default)]
pub struct BinView{
    query:String,order:Vec<usize>,key:Option<(String,usize,bool,usize)>,
    column:usize,reverse:bool,selected:BTreeSet<usize>,anchor:Option<usize>,
    icons:Icons,restore:bool,
}
impl BinView{
    pub fn reset(&mut self){self.key=None;self.restore=false;self.anchor=None;self.selected.clear();}
    fn arrange(&mut self,items:&[Deleted]){
        let key=(self.query.trim().to_lowercase(),self.column,self.reverse,items.len());
        if self.key.as_ref()==Some(&key){return;}
        let q=&key.0;
        self.order=(0..items.len()).filter(|&i|q.is_empty()||items[i].name.to_lowercase().contains(q)||items[i].origin.to_lowercase().contains(q)).collect();
        match self.column{
            1=>self.order.sort_by_cached_key(|&i|items[i].name.to_lowercase()),
            2=>self.order.sort_by_cached_key(|&i|items[i].origin.to_lowercase()),
            3=>self.order.sort_by_key(|&i|std::cmp::Reverse(items[i].bytes)),
            _=>self.order.sort_by_key(|&i|std::cmp::Reverse(items[i].timestamp)),
        }
        if self.reverse{self.order.reverse();}
        self.selected.clear();self.anchor=None;self.key=Some(key);
    }
    pub fn show(&mut self,ui:&mut Ui,items:&[Deleted],job:&mut Option<Job<Vec<Deleted>>>)->bool{
        let back=false;
        let busy=job.is_some();
        let wide=ui.available_width()>650.;
        ui.add_space(5.);
        ui.horizontal(|ui|{
            ui.add_space(5.);
            ui.label(RichText::new("\u{e74d}").size(22.).color(ACCENT));
            ui.add_space(4.);
            ui.label(RichText::new("Recycle Bin").size(21.).strong());
            ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                if tool(ui,"\u{e72c}","Refresh   F5",false,!busy)||(!busy&&ui.input(|i|i.key_pressed(Key::F5))){*job=Some(worker(||recycle(vec![])));}
                let w=(ui.available_width()-8.).clamp(50.,252.);
                ui.add_sized([w,32.],TextEdit::singleline(&mut self.query).hint_text("\u{e721}    Search deleted items").margin(vec2(9.,6.)));
            });
        });
        self.arrange(items);
        ui.add_space(12.);
        ui.horizontal(|ui|{
            let n=self.selected.len();
            if ui.add_enabled(n>0&&!busy,Button::new(format!("\u{e7a7}   Restore{}",if n>0{format!("  ({n})")}else{String::new()})).fill(if n>0{SELECT}else{TILE})).on_hover_text("Restore selection to original folders").clicked(){self.restore=true;}
            if ui.button(if n==self.order.len()&&n>0{"Clear selection"}else{"Select all"}).clicked()||(!ui.ctx().wants_keyboard_input()&&ui.input(|i|i.modifiers.ctrl&&i.key_pressed(Key::A))){
                if n==self.order.len(){self.selected.clear();}else{self.selected=self.order.iter().copied().collect();}
            }
            if busy{ui.spinner();}else{
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{ui.weak(format!("{} items  ",self.order.len()));});
            }
        });
        ui.add_space(9.);ui.separator();
        let width=(ui.available_width()-14.).max(180.);
        let date=if wide{176.}else{0.};
        let size=if width>500.{92.}else{0.};
        let folder=if wide{(width-date-size)*0.46}else{0.};
        let name=width-date-size-folder;
        let (head,_)=ui.allocate_exact_size(vec2(width,31.),Sense::hover());
        for (i,label,x,w) in [(1,"Name",0.,name),(2,"Original location",name,folder),(0,"Date deleted",name+folder,date),(3,"Size",name+folder+date,size)]{
            if w==0.{continue;}
            let r=Rect::from_min_size(head.min+vec2(x,0.),vec2(w,31.));
            let res=ui.interact(r,ui.id().with(("bin-order",i)),Sense::click());
            if res.hovered(){ui.painter().rect_filled(r,5,TILE);}
            text(ui,r.left_center()+vec2(12.,0.),label,13.,MUTED,w-25.);
            if self.column==i{glyph(ui,r.right_center()-vec2(15.,0.),if self.reverse{"\u{e70e}"}else{"\u{e70d}"},10.,ACCENT);}
            if res.clicked(){self.reverse=self.column==i&&!self.reverse;self.column=i;}
        }
        ui.separator();
        if self.order.is_empty(){
            ui.add_space(ui.available_height()*0.23);
            ui.vertical_centered(|ui|{
                ui.label(RichText::new("\u{e74d}").size(42.).color(MUTED));
                ui.add_space(9.);
                ui.heading(if busy{"Loading deleted items…"}else if items.is_empty(){"Your Recycle Bin is empty"}else{"No matching items"});
            });
        }else{
            let height=if wide{44.}else{62.};
            ScrollArea::vertical().auto_shrink([false,false]).id_salt(("deleted",&self.key)).show_rows(ui,height,self.order.len(),|ui,range|{
                for n in range{
                    let i=self.order[n];let item=&items[i];
                    let (r,res)=ui.allocate_exact_size(vec2(width,height),Sense::click());
                    if res.clicked()||(res.secondary_clicked()&&!self.selected.contains(&i)){
                        let m=ui.input(|i|i.modifiers);
                        if !m.ctrl{self.selected.clear();}
                        if m.shift{
                            let a=self.anchor.unwrap_or(n);self.selected.extend(self.order[a.min(n)..=a.max(n)].iter().copied());
                        }else{
                            if !self.selected.insert(i){self.selected.remove(&i);}self.anchor=Some(n);
                        }
                    }
                    let active=self.selected.contains(&i);
                    if active||res.hovered(){ui.painter().rect_filled(r,7,if active{SELECT}else{TILE});}
                    if active{ui.painter().rect_filled(Rect::from_center_size(r.left_center()+vec2(2.,0.),vec2(3.,22.)),2,ACCENT);}
                    let p=r.left_center();
                    let kind=if item.folder{"Folder"}else{item.name.rsplit_once('.').map_or("File",|(_,ext)|ext)};
                    shell(ui,&mut self.icons,kind,None,p+vec2(25.,0.),25.);
                    text(ui,p+vec2(50.,if wide{0.}else{-10.}),&item.name,14.,INK,name-60.);
                    if wide{
                        text(ui,p+vec2(name+12.,0.),&item.origin,13.,MUTED,folder-23.);
                        text(ui,p+vec2(name+folder+12.,0.),&item.date,13.,MUTED,date-18.);
                    }else{text(ui,p+vec2(50.,11.),&item.origin,12.,MUTED,name-59.);}
                    if size>0.{text(ui,p+vec2(width-size+12.,0.),&item.size,13.,MUTED,size-14.);}
                    res.on_hover_text(format!("{}\n{}\n{}   {}",item.name,item.origin,item.date,item.size)).context_menu(|ui|{
                        if ui.add_enabled(!busy,Button::new("Restore selection")).clicked(){self.restore=true;ui.close_menu();}
                        if ui.button("Copy original location").clicked(){ui.ctx().copy_text(item.origin.clone());ui.close_menu();}
                    });
                }
            });
        }
        if self.restore{
            let dialog=Modal::new(Id::new("restore items")).show(ui.ctx(),|ui|{
                ui.set_width(365.);ui.heading("Restore selected items?");
                ui.label(format!("Return {} items to their original folders.",self.selected.len()));
                for &i in self.selected.iter().take(4){ui.add(Label::new(&items[i].name).truncate());}
                ui.horizontal(|ui|{
                    if ui.button("Cancel").clicked(){self.restore=false;}
                    if ui.add_enabled(!busy&&!self.selected.is_empty(),Button::new("Restore").fill(SELECT)).clicked(){
                        let paths=self.selected.iter().map(|&i|items[i].id.clone()).collect();
                        *job=Some(worker(move||recycle(paths)));self.restore=false;
                    }
                });
            });
            if dialog.should_close(){self.restore=false;}
        }
        back
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn sort_and_filter_drop_hidden_selection(){
        let items:Vec<_>=["three.txt","one.txt","two.txt"].iter().enumerate().map(|(i,name)|Deleted{
            name:name.to_string(),folder:false,timestamp:i as i64,bytes:10-i as u64,origin:"Downloads".into(),
            size:String::new(),date:String::new(),id:name.to_string().into()
        }).collect();
        let mut bin=BinView::default();
        bin.arrange(&items);assert_eq!(bin.order,[2,1,0]);
        bin.column=1;bin.arrange(&items);assert_eq!(bin.order,[1,0,2]);
        bin.selected.insert(0);bin.arrange(&items);assert!(bin.selected.contains(&0));
        bin.query="TWO".into();bin.arrange(&items);assert_eq!(bin.order,[2]);assert!(bin.selected.is_empty());
    }
}
