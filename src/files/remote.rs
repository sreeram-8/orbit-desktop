//! Bounded, session-only previews for high latency directory listings.
use super::*;
use std::{collections::VecDeque, sync::{Arc,atomic::{AtomicBool,Ordering}},time::Instant};
const LIMIT:usize=128;

#[derive(Default)]
pub struct Stream{
    pending:Option<std::sync::mpsc::Receiver<Vec<Entry>>>,
    cancel:Option<Arc<AtomicBool>>,
    recent:VecDeque<(PathBuf,Instant,Vec<Entry>)>,
}
impl Drop for Stream{fn drop(&mut self){self.stop();}}
impl Stream{
    pub fn stop(&mut self){
        if let Some(flag)=self.cancel.take(){flag.store(true,Ordering::Relaxed);}
        self.pending=None;
    }
    pub fn remember(&mut self,path:&Path,list:&[Entry]){
        self.recent.retain(|(p,_,_)|p!=path);
        if !list.is_empty(){
            self.recent.push_front((path.to_owned(),Instant::now(),list.iter().take(LIMIT).cloned().collect()));
            self.recent.truncate(6);
        }
    }
    pub fn cached(&self,path:&Path)->Vec<Entry>{
        self.recent.iter().find(|(p,time,_)|p==path&&time.elapsed()<Duration::from_secs(30))
            .map(|(_,_,v)|v.clone()).unwrap_or_default()
    }
    pub fn first(&mut self)->Option<Vec<Entry>>{self.pending.as_ref()?.try_recv().ok()}
    pub fn start(&mut self,path:PathBuf,sort:usize,reverse:bool)->Job<Vec<Entry>>{
        self.stop();
        let (tx,rx)=std::sync::mpsc::channel();
        self.pending=Some(rx);
        let cancelled=Arc::new(AtomicBool::new(false));self.cancel=Some(cancelled.clone());
        worker(move||{
            let entries=enumerate(&path,&cancelled,|slice|{let _=tx.send(sorted(slice.to_vec(),sort,reverse));})?;
            if cancelled.load(Ordering::Relaxed){return Err("Cancelled".into());}
            Ok(sorted(entries,sort,reverse))
        })
    }
}

fn enumerate(path:&Path,cancel:&AtomicBool,first:impl FnOnce(&[Entry]))->Result<Vec<Entry>,String>{
    use std::os::windows::ffi::{OsStrExt,OsStringExt};
    use windows_sys::Win32::{Foundation::*,Storage::FileSystem::*};
    struct Search(HANDLE);
    impl Drop for Search{fn drop(&mut self){unsafe{FindClose(self.0);}}}
    let pattern:Vec<u16>=path.join("*").as_os_str().encode_wide().chain([0]).collect();
    let mut item:WIN32_FIND_DATAW=unsafe{std::mem::zeroed()};
    let ptr=std::ptr::addr_of_mut!(item).cast();
    let mut raw=unsafe{FindFirstFileExW(pattern.as_ptr(),FindExInfoBasic,ptr,FindExSearchNameMatch,std::ptr::null(),FIND_FIRST_EX_LARGE_FETCH)};
    if raw==INVALID_HANDLE_VALUE{
        // Some UNC providers reject the large-fetch flag.
        raw=unsafe{FindFirstFileW(pattern.as_ptr(),&mut item)};
        if raw==INVALID_HANDLE_VALUE{
            if unsafe{GetLastError()}==ERROR_FILE_NOT_FOUND{return Ok(Vec::new());}
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    let handle=Search(raw);
    let mut entries=Vec::new();let mut publish=Some(first);
    let started=Instant::now();
    while !cancel.load(Ordering::Relaxed){
        let len=item.cFileName.iter().position(|&v|v==0).unwrap_or(item.cFileName.len());
        let file=std::ffi::OsString::from_wide(&item.cFileName[..len]);
        if file!="."&&file!=".."{
            let full=path.join(&file);
            let name=file.to_string_lossy().into_owned();
            let folder=item.dwFileAttributes&FILE_ATTRIBUTE_DIRECTORY!=0;
            let kind=if folder{"Folder".into()}else{full.extension().map(|s|s.to_string_lossy().to_uppercase()).unwrap_or("File".into())};
            let stamp=item.ftLastWriteTime;
            let ticks=(u64::from(stamp.dwHighDateTime)<<32)|u64::from(stamp.dwLowDateTime);
            let date=ticks.checked_sub(116444736000000000).and_then(|v|std::time::UNIX_EPOCH.checked_add(Duration::new(v/10_000_000,((v%10_000_000)*100) as u32)));
            entries.push(Entry{folded:name.to_lowercase(),name,path:full,kind,folder,date,
                hidden:item.dwFileAttributes&FILE_ATTRIBUTE_HIDDEN!=0,
                size:(u64::from(item.nFileSizeHigh)<<32)|u64::from(item.nFileSizeLow)});
            if publish.is_some()&&(entries.len()>=LIMIT||started.elapsed()>=Duration::from_millis(45)){
                if let Some(f)=publish.take(){f(&entries);}
            }
        }
        if unsafe{FindNextFileW(handle.0,&mut item)}==0{
            if unsafe{GetLastError()}!=ERROR_NO_MORE_FILES{return Err(std::io::Error::last_os_error().to_string());}
            break;
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn listing_preserves_sizes_and_stops_after_preview(){
        let dir=env::temp_dir().join(format!("orbit-enum-{}",std::process::id()));
        fs::create_dir(&dir).unwrap();
        for i in 0..256{fs::write(dir.join(format!("entry {i}.txt")),b"orbit").unwrap();}
        let stop=AtomicBool::new(false);
        let batch=enumerate(&dir,&stop,|v|{assert!(!v.is_empty());stop.store(true,Ordering::Relaxed);}).unwrap();
        assert!(batch.len()<=LIMIT);
        stop.store(false,Ordering::Relaxed);
        let all=enumerate(&dir,&stop,|_|{}).unwrap();
        assert_eq!(all.len(),256);
        assert!(all.iter().all(|e|e.size==5&&e.kind=="TXT"&&e.date.is_some()));
        let mut stream=Stream::default();stream.remember(&dir,&all);
        assert_eq!(stream.cached(&dir).len(),LIMIT);
        assert!(stream.cached(Path::new("other")).is_empty());
        for i in 0..256{fs::remove_file(dir.join(format!("entry {i}.txt"))).unwrap();}
        fs::remove_dir(dir).unwrap();
    }
}
