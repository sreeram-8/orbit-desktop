use super::*;
use std::{io::Read, os::windows::ffi::OsStrExt, time::SystemTime};
use windows_sys::Win32::{Storage::FileSystem::GetDiskFreeSpaceExW, UI::Shell::*};

pub type Job<T> = std::sync::mpsc::Receiver<Result<T,String>>;

pub fn worker<T: Send + 'static>(f: impl FnOnce() -> Result<T,String> + Send + 'static) -> Job<T> {
    let (tx,rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let _ = tx.send(f()); });
    rx
}

pub fn poll<T>(job: &mut Option<Job<T>>) -> Option<Result<T,String>> {
    let result = match job.as_ref()?.try_recv() {
        Ok(r) => r,
        Err(std::sync::mpsc::TryRecvError::Empty) => return None,
        Err(_) => Err("Background operation stopped".into()),
    };
    *job = None;
    Some(result)
}

#[derive(Clone)]
pub struct Entry {
    pub hidden:bool, pub folded:String,
    pub name: String, pub path: PathBuf, pub folder: bool, pub size: u64,
    pub date: Option<SystemTime>, pub kind: String,
}
impl Entry {
    pub fn modified(&self) -> String {
        self.date.map(|d| chrono::DateTime::<chrono::Local>::from(d).format("%d %b %Y  %H:%M").to_string()).unwrap_or_default()
    }
}
pub fn scan(path:PathBuf) -> Result<Vec<Entry>,String> {
    let mut list = Vec::new();
    let remote=workspace::remote(&path);
    for item in fs::read_dir(path).map_err(|e|e.to_string())? {
        let item = item.map_err(|e|e.to_string())?;
        let path = item.path();
        let meta = item.metadata().ok();
        let folder = meta.as_ref().is_some_and(|m|m.is_dir()) || (!remote && item.file_type().is_ok_and(|t|t.is_symlink()) && path.is_dir());
        let kind = if folder { "Folder".to_string() } else {
            path.extension().map(|s|s.to_string_lossy().to_uppercase()).unwrap_or_else(||"File".into())
        };
        let name=item.file_name().to_string_lossy().into_owned();
        use std::os::windows::fs::MetadataExt;
        list.push(Entry {hidden:meta.as_ref().is_some_and(|m|m.file_attributes()&2!=0),path,folder,kind,folded:name.to_lowercase(),name,
            date:meta.as_ref().and_then(|m|m.modified().ok()),size:meta.map_or(0,|m|m.len())});
    }
    Ok(list)
}

pub struct Drive {pub label:String,pub path:PathBuf, pub free:u64,pub total:u64}
pub fn drives() -> Result<Vec<Drive>,String> {
    Ok(win::drives().into_iter().map(|path| {
        let wide:Vec<_>=path.as_os_str().encode_wide().chain([0]).collect();
        let (mut free,mut total)=(0,0);
        unsafe { GetDiskFreeSpaceExW(wide.as_ptr(),&mut free,&mut total,std::ptr::null_mut()); }
        let mut buf=[0u16;261];
        let ok=unsafe{windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW(wide.as_ptr(),buf.as_mut_ptr(),261,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),0)};
        let n=buf.iter().position(|&v|v==0).unwrap_or(buf.len());
        let volume=if ok==0||n==0{"Drive".to_string()}else{String::from_utf16_lossy(&buf[..n])};
        let label=format!("{volume} ({})",path.to_string_lossy().trim_end_matches('\\'));
        Drive{path,free,total,label}
    }).collect())
}

pub enum Preview { Text(String), Image(ColorImage), Info(String) }

pub fn preview(path:PathBuf, kind:String, size:u64) -> Result<Preview,String> {
    if kind=="Folder" {
        let count=fs::read_dir(path).map_err(|e|e.to_string())?.take(10001).count();
        return Ok(Preview::Info(if count>10000 {"10,000+ items".into()} else {format!("{count} items")}));
    }
    match kind.as_str() {
        "PNG"|"JPG"|"JPEG"|"WEBP"|"GIF"|"BMP" if size<=32*1024*1024 => {
            let mut reader=image::ImageReader::open(path).map_err(|e|e.to_string())?;
            let mut limits=image::Limits::default();
            limits.max_alloc=Some(128*1024*1024);
            limits.max_image_width=Some(10000);
            limits.max_image_height=Some(10000);
            reader.limits(limits);
            let pic=reader.decode().map_err(|e|e.to_string())?.thumbnail(720,720).into_rgba8();
            Ok(Preview::Image(ColorImage::from_rgba_unmultiplied([pic.width() as usize,pic.height() as usize],pic.as_raw())))
        }
        "TXT"|"MD"|"RS"|"CSV"|"JSON"|"TOML"|"PY"|"JS"|"CSS"|"HTML"|"XML"|"LOG"|"YAML"|"YML"|"INI"|"CPP"|"C"|"TS" => {
            let mut buf=Vec::new();
            fs::File::open(path).and_then(|f|f.take(16384).read_to_end(&mut buf)).map_err(|e|e.to_string())?;
            let mut text=String::from_utf8_lossy(&buf).into_owned();
            if size>buf.len() as u64 {text.push_str("\n… Preview limited to 16 KB");}
            Ok(Preview::Text(text))
        }
        _=>Ok(Preview::Info("No inline preview for this file".into())),
    }
}

pub fn transfer(paths:Vec<PathBuf>, dest:PathBuf, cut:bool) -> Result<(),String> {
    if paths.is_empty() || !dest.is_dir() || !dest.is_absolute() { return Err("Choose a destination folder".into()); }
    let mut from=Vec::new();
    for path in &paths {
        if !path.is_absolute() || !path.exists() || (path.is_dir() && dest.starts_with(path)) {
            return Err(format!("Cannot transfer {}",path.display()));
        }
        if cut && path.parent()==Some(dest.as_path()) {return Err("Already in this folder".into());}
        from.extend(path.as_os_str().encode_wide().chain([0]));
    }
    from.push(0);
    let to:Vec<_>=dest.as_os_str().encode_wide().chain([0,0]).collect();
    // Windows handles conflicts and progress. Do not suppress its confirmation dialogs.
    unsafe {
        let mut op:SHFILEOPSTRUCTW=std::mem::zeroed();
        op.wFunc=if cut {FO_MOVE} else {FO_COPY};
        op.pFrom=from.as_ptr();
        op.pTo=to.as_ptr();
        op.fFlags=(FOF_ALLOWUNDO | FOF_RENAMEONCOLLISION) as _;
        let code=SHFileOperationW(&mut op);
        if op.fAnyOperationsAborted!=0 {return Err("Transfer interrupted. Check both folders.".into());}
        if code!=0 {return Err(format!("Windows transfer error {code}. Check both folders."));}
    }
    Ok(())
}

pub struct Prompt { pub action:&'static str, pub paths:Vec<PathBuf>, pub name:String }
impl Prompt {
    pub fn apply(self)->Result<(),String>{
        if self.action=="Recycle" {return trash::delete_all(&self.paths).map_err(|e|e.to_string());}
        let name=self.name.trim();
        if name.is_empty() || name.ends_with('.') || name.contains(&['/','\\',':'][..]) {
            return Err("Enter a valid file or folder name".into());
        }
        let path=&self.paths[0];
        let target=if self.action=="Rename" {path.with_file_name(name)} else {path.join(name)};
        if target.try_exists().map_err(|e|e.to_string())? {return Err("That name already exists".into());}
        if self.action=="New text file"{return fs::File::create_new(target).map(|_|()).map_err(|e|e.to_string());}
        if self.action=="Rename" {fs::rename(path,target)} else {fs::create_dir(target)}.map_err(|e|e.to_string())
    }
}

pub fn sorted(mut list:Vec<Entry>,column:usize,reverse:bool)->Vec<Entry>{
    list.sort_unstable_by(|a,b|{
        b.folder.cmp(&a.folder).then_with(||{
            let order=match column{
                1=>b.date.cmp(&a.date),
                2=>a.kind.cmp(&b.kind),
                3=>b.size.cmp(&a.size),
                _=>std::cmp::Ordering::Equal,
            }.then_with(||a.folded.cmp(&b.folded)).then_with(||a.path.cmp(&b.path));
            if reverse{order.reverse()}else{order}
        })
    });
    list
}

pub struct Query<'a>(Vec<(bool,&'a str)>);
impl<'a> Query<'a>{
    pub fn new(s:&'a str)->Self{
        Self(s.split_whitespace().map(|word|match word.strip_prefix('-'){
            Some(rest) if !rest.is_empty()=>(true,rest),
            _=>(false,word)
        }).collect())
    }
    pub fn accepts(&self,name:&str,folder:bool)->bool{
        self.0.iter().all(|&(exclude,term)|{
            let hit=match term{
                "kind:folder"=>folder,
                "kind:file"=>!folder,
                _=>if let Some(ext)=term.strip_prefix("ext:").or_else(||term.strip_prefix("*.")){
                    !folder && name.rsplit_once('.').is_some_and(|(_,suffix)|ext.split(',').any(|x|x==suffix))
                }else{name.contains(term)}
            };
            hit!=exclude
        })
    }
}

pub fn matching(entries:&[Entry],folded_query:&str)->Vec<usize>{
    if folded_query.is_empty(){return (0..entries.len()).collect();}
    let query=Query::new(folded_query);
    entries.iter().enumerate().filter_map(|(i,e)|query.accepts(&e.folded,e.folder).then_some(i)).collect()
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::time::Instant;

    fn file(i:u64)->Entry{
        let name=format!("Report {i:06}.txt");
        Entry{hidden:false,folded:name.to_lowercase(),path:PathBuf::from(&name),name,folder:false,
            size:i,date:None,kind:"TXT".into()}
    }

    #[test]
    fn folder_first_and_sort_directions(){
        let mut dir=file(3);dir.folder=true;
        let entries=sorted(vec![file(1),dir,file(2)],3,false);
        assert!(entries[0].folder);
        assert_eq!(entries[1].size,2);
        let entries=sorted(entries,3,true);
        assert!(entries[0].folder);
        assert_eq!(entries[1].size,1);
        assert_eq!(matching(&entries,"000002"),vec![2]);
        assert!(matching(&entries,"no-match").is_empty());
    }

    #[test]
    fn combined_filters(){
        let q=Query::new("summer trip ext:jpg,png -draft");
        assert!(q.accepts("trip summer.png",false));
        assert!(!q.accepts("summer trip draft.jpg",false));
        assert!(!q.accepts("summer trip.png",true));
        assert!(Query::new("kind:folder -old").accepts("projects",true));
        assert!(Query::new("*.rs kind:file").accepts("main.rs",false));
    }
    #[test]
    fn compare_filtering(){
        // Same in-memory data and query as the 0.3.1 visible-row algorithm.
        // Excludes disk, creation of folded names, GPU work and application startup.
        let entries:Vec<_>=(0..100_000).map(file).collect();
        let q="0120";
        let start=Instant::now();
        let mut old=Vec::new();
        for _ in 0..30 {
            old=entries.iter().enumerate().filter_map(|(i,e)|
                e.name.to_lowercase().contains(q).then_some(i)).collect::<Vec<_>>();
            std::hint::black_box(&old);
        }
        let baseline=start.elapsed();
        let start=Instant::now();
        let cached=matching(&entries,q);
        for _ in 1..30{std::hint::black_box(&cached);}
        let updated=start.elapsed();
        assert_eq!(cached,old);
        assert!(!cached.is_empty());
        let report=format!("Orbit filter benchmark: 100000 synthetic entries, 30 redraws, {} matches. Old {:.3} ms, cached {:.3} ms. Excludes disk, startup, folded-name preparation and rendering.",cached.len(),baseline.as_secs_f64()*1000.,updated.as_secs_f64()*1000.);
        println!("{report}");
        if let Ok(path)=env::var("GITHUB_STEP_SUMMARY"){
            use std::io::Write;
            writeln!(fs::OpenOptions::new().append(true).create(true).open(path).unwrap(),"{report}").unwrap();
        }
    }
}
