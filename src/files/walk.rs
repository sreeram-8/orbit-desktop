use super::*;
use std::{os::windows::fs::MetadataExt, sync::{Arc, atomic::{AtomicBool, AtomicUsize, Ordering}}};
use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

// The receiver belongs to one tab (or preview). Closing it cancels that walk.
pub struct Walk {
    pub job: Option<Job<Report>>,
    stop: Arc<AtomicBool>,
    visited: Arc<AtomicUsize>,
}
#[derive(Default)]
pub struct Report {
    pub matches: Vec<Entry>,
    pub files: usize,pub folders:usize,pub allocated:u64,
    pub bytes: u64,
    pub skipped: usize,
    pub limited: bool,
}
impl Drop for Walk {
    fn drop(&mut self) { self.stop.store(true,Ordering::Relaxed); }
}
impl Walk {
    pub fn visited(&self) -> usize { self.visited.load(Ordering::Relaxed) }
    pub fn start(root:PathBuf, query:Option<(String,bool)>)->Self {
        let stop=Arc::new(AtomicBool::new(false));
        let visited=Arc::new(AtomicUsize::new(0));
        let (cancel,count)=(stop.clone(),visited.clone());
        let job=worker(move||{
            let filter=query.as_ref().map(|(s,h)|(Query::new(s),*h));
            let mut report=Report::default();
            let mut dirs=vec![root.clone()];
            while let Some(dir)=dirs.pop(){
                if cancel.load(Ordering::Relaxed){break;}
                let iter=match fs::read_dir(&dir){
                    Ok(i)=>i,
                    Err(e) if dir==root=>return Err(e.to_string()),
                    Err(_)=>{report.skipped+=1;continue;}
                };
                for item in iter{
                    if cancel.load(Ordering::Relaxed){return Ok(report);}
                    let Ok(item)=item else{report.skipped+=1;continue;};
                    let Ok(meta)=item.metadata() else{report.skipped+=1;continue;};
                    count.fetch_add(1,Ordering::Relaxed);
                    if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                        report.skipped+=1;
                        continue;
                    }
                    let hidden=meta.file_attributes()&2!=0;
                    if hidden && matches!(filter,Some((_,false))){continue;}
                    if meta.is_dir(){report.folders+=1;dirs.push(item.path());}
                    else{
                        report.files+=1;
                        if filter.is_none(){report.allocated=report.allocated.saturating_add(allocation(&item.path()).unwrap_or(meta.len()));}
                        report.bytes=report.bytes.saturating_add(meta.len());
                    }
                    if let Some((q,_))=&filter{
                        let name=item.file_name().to_string_lossy().into_owned();
                        let folded=name.to_lowercase();
                        if q.accepts(&folded,meta.is_dir()){
                            let path=item.path();
                            let kind=if meta.is_dir(){"Folder".into()}else{
                                path.extension().map(|s|s.to_string_lossy().to_uppercase()).unwrap_or_else(||"File".into())
                            };
                            report.matches.push(Entry{path,hidden,folded,name,kind,folder:meta.is_dir(),size:meta.len(),date:meta.modified().ok()});
                            if report.matches.len()>=10_000 {report.limited=true;return Ok(report);}
                        }
                    }
                }
            }
            Ok(report)
        });
        Self{job:Some(job),stop,visited}
    }
}

fn settings_path()->Option<PathBuf>{
    env::var_os("LOCALAPPDATA").map(|base|PathBuf::from(base).join("Orbit Desktop").join("pins.txt"))
}
pub fn pins()->Vec<PathBuf>{
    settings_path().and_then(|path|fs::read_to_string(path).ok()).unwrap_or_default()
        .lines().map(PathBuf::from).filter(|p|p.is_absolute()).collect()
}
pub fn save_pins(pins:&[PathBuf])->Result<(),String>{
    let path=settings_path().ok_or("Cannot locate your profile")?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e|e.to_string())?;
    let value=pins.iter().map(|p|p.display().to_string()).collect::<Vec<_>>().join("\n");
    fs::write(path,value).map_err(|e|e.to_string())
}
pub fn allocation(path:&Path)->Option<u64>{
    use std::os::windows::ffi::OsStrExt;
    let wide:Vec<_>=path.as_os_str().encode_wide().chain([0]).collect();
    let mut high=0;
    let low=unsafe{windows_sys::Win32::Storage::FileSystem::GetCompressedFileSizeW(wide.as_ptr(),&mut high)};
    (low!=u32::MAX).then_some((high as u64)<<32|low as u64)
}
