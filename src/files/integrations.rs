use super::*;
use std::os::windows::{process::CommandExt,ffi::OsStrExt};
use serde::Deserialize;

// Only fixed scripts run. Paths travel as data, never PowerShell source.
fn shell(code:&str,paths:&[PathBuf])->Result<String,String>{
    let exe=PathBuf::from(env::var_os("SystemRoot").ok_or("Missing Windows folder")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let input=serde_json::to_string(&serde_json::json!({"paths":paths})).map_err(|e|e.to_string())?;
    if input.len()>24000{return Err("Select fewer items at once".into());}
    let script=format!("$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);$p=(ConvertFrom-Json -InputObject $env:ORBIT_INPUT).paths;{code}");
    let out=Command::new(exe).creation_flags(0x08000000).env("ORBIT_INPUT",input)
        .args(["-NoProfile","-NonInteractive","-STA","-Command",&script]).output().map_err(|e|e.to_string())?;
    if !out.status.success(){return Err(String::from_utf8_lossy(&out.stderr).chars().take(300).collect());}
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
#[derive(Default,Deserialize)]
pub struct Locations{pub pins:Vec<PathBuf>,pub linux:Vec<String>,pub cloud:Vec<PathBuf>,pub network:Vec<PathBuf>}
pub fn locations()->Result<Locations,String>{
    let data=shell(r#"
$s=New-Object -ComObject Shell.Application
$q=$s.Namespace('shell:::{679F85CB-0220-4080-B29B-5540CC05AAB6}')
if(!$q){$q=$s.Namespace('shell:Quick Access')}
$pins=@(foreach($i in $(if($q){$q.Items()})){
 if($i.IsFolder -and ($i.IsFileSystem -or $i.Path -match '^[a-z]:\\')){
  $verbs=@($i.Verbs() | ForEach-Object { ([string]$_.Name).Replace('&','') })
  if(!($verbs -match '^Pin to (Quick access|Home)$')){[string]$i.Path}
 }
})
$linux=@(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Lxss\*' -ErrorAction SilentlyContinue | ForEach-Object {if($_.DistributionName){[string]$_.DistributionName}})
$cloud=@(Get-ItemProperty 'HKCU:\Software\Microsoft\OneDrive\Accounts\*' -ErrorAction SilentlyContinue | ForEach-Object {if($_.UserFolder){[string]$_.UserFolder}})
$network=@([IO.DriveInfo]::GetDrives() | Where-Object DriveType -eq Network | ForEach-Object {$_.Name})
ConvertTo-Json -Compress -InputObject @{pins=$pins;linux=$linux;cloud=$cloud;network=$network}
"#,&[])?;
    serde_json::from_str(&data).map_err(|e|e.to_string())
}

#[derive(Deserialize)]
pub struct Deleted{pub folder:bool,pub timestamp:i64,pub bytes:u64,pub name:String,pub origin:String,pub date:String,pub size:String,pub id:PathBuf}
// Read via the current user's Windows Shell namespace, never the raw bin directories.
pub fn recycle(restore:Vec<PathBuf>)->Result<Vec<Deleted>,String>{
    if !restore.is_empty(){
        // Only use the alternate reader before an operation. Never retry a partial restore.
        let listed=trash::os_limited::list().map_err(|e|e.to_string())?;
        let ids:BTreeSet<_>=restore.iter().cloned().collect();
        let selected:Vec<_>=listed.into_iter().filter(|e|ids.contains(Path::new(&e.id))).collect();
        if selected.len()!=ids.len(){return shell_recycle(restore);}
        for item in &selected{
            let target=item.original_parent.join(&item.name);
            if target.try_exists().map_err(|e|e.to_string())?{
                return Err(format!("{} already exists. Rename it before restoring.",target.display()));
            }
        }
        trash::os_limited::restore_all(selected).map_err(|e|format!("Restore failed. Refresh to check which items remain. {e}"))?;
    }
    native_rows().or_else(|_|shell_recycle(Vec::new()))
}

fn native_rows()->Result<Vec<Deleted>,String>{
    let items=trash::os_limited::list().map_err(|e|e.to_string())?;
    Ok(items.into_iter().map(|item|{
        let id=PathBuf::from(&item.id);
        let info=if id.is_absolute(){fs::symlink_metadata(&id).ok()}else{None};
        let (folder,bytes)=if let Some(meta)=info{(meta.is_dir(),meta.len())}
            else{match trash::os_limited::metadata(&item).map(|m|m.size){
                Ok(trash::TrashItemSize::Bytes(n))=>(false,n),
                Ok(trash::TrashItemSize::Entries(_))=>(true,0),
                _=>(false,0),
            }};
        let timestamp=item.time_deleted;
        let date=chrono::DateTime::from_timestamp(timestamp,0).filter(|_|timestamp>0)
            .map(|d|d.with_timezone(&chrono::Local).format("%d %b %Y, %H:%M").to_string()).unwrap_or_default();
        Deleted{folder,timestamp,bytes,name:item.name.to_string_lossy().into_owned(),
            origin:item.original_parent.display().to_string(),date,
            size:if folder{"—".into()}else{crate::bytes(bytes)},id}
    }).collect())
}
fn shell_recycle(restore:Vec<PathBuf>)->Result<Vec<Deleted>,String>{
    let data=shell(r#"
$b=(New-Object -ComObject Shell.Application).Namespace(10)
if(!$b){throw 'Recycle Bin unavailable'}
if($p.Count){
 $targets=@($b.Items() | Where-Object {$p -contains $_.Path})
 if($targets.Count -ne $p.Count){throw 'Item no longer available. Refresh and try again.'}
 foreach($item in $targets){$item.InvokeVerb('undelete')}
 for($k=0;$k -lt 12;$k++){
  Start-Sleep -Milliseconds 250
  if(!($b.Items() | Where-Object {$p -contains $_.Path})){break}
 }
 if($k -eq 12){throw 'Restore not confirmed. Check Windows prompts, then refresh.'}
}
$rows=@(foreach($i in $b.Items()){
 $stamp=0
 try{$stamp=([datetime]$i.ExtendedProperty('System.Recycle.DateDeleted')).Ticks}catch{}
 $length=0
 try{$length=[uint64]$i.ExtendedProperty('System.Size')}catch{}
 @{folder=[bool]$i.IsFolder;timestamp=$stamp;bytes=$length;name=[string]$i.Name;origin=[string]$b.GetDetailsOf($i,1);date=[string]$b.GetDetailsOf($i,2);size=[string]$b.GetDetailsOf($i,3);id=[string]$i.Path}
})
ConvertTo-Json -Compress -InputObject $rows
"#,&restore)?;
    serde_json::from_str(&data).map_err(|e|e.to_string())
}
pub fn compress(mut paths:Vec<PathBuf>,out:PathBuf)->Result<(),String>{
    let parent=out.parent().ok_or("Choose a destination folder")?.canonicalize().map_err(|e|e.to_string())?;
    if paths.is_empty()||out.exists()||paths.iter().any(|p|out.starts_with(p)||p.canonicalize().is_ok_and(|src|parent.starts_with(src))){return Err("Choose a new ZIP outside the source folder".into());}
    paths.insert(0,out);
    shell(r#"
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
function Add-Entry($item,$name){
 if($item.Attributes -band [IO.FileAttributes]::ReparsePoint){throw "Cannot archive link or cloud placeholder $name"}
 if($item.PSIsContainer){
  $null=$zip.CreateEntry($name+'/')
  foreach($child in Get-ChildItem -LiteralPath $item.FullName -Force){Add-Entry $child ($name+'/'+$child.Name)}
 }else{$null=[IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,$item.FullName,$name)}
}
$stream=[IO.File]::Open($p[0],'CreateNew','Write','None')
$ok=$false
try{
 $zip=[IO.Compression.ZipArchive]::new($stream,'Create')
 try{foreach($file in $p[1..($p.Count-1)]){$i=Get-Item -Force -LiteralPath $file;Add-Entry $i $i.Name}}finally{$zip.Dispose()}
 $ok=$true
}finally{$stream.Dispose();if(!$ok){[IO.File]::Delete($p[0])}}
"#,&paths).map(|_|())
}

pub fn convert(path:PathBuf,dest:PathBuf,format:image::ImageFormat)->Result<(),String>{
    let mut reader=image::ImageReader::open(path).map_err(|e|e.to_string())?;
    let mut limits=image::Limits::default();limits.max_alloc=Some(256*1024*1024);reader.limits(limits);
    let pic=reader.decode().map_err(|e|e.to_string())?;
    let mut bytes=std::io::Cursor::new(Vec::new());
    if format==image::ImageFormat::Jpeg{image::DynamicImage::ImageRgb8(pic.to_rgb8())}else{pic}
        .write_to(&mut bytes,format).map_err(|e|e.to_string())?;
    use std::io::Write;
    fs::File::create_new(dest).and_then(|mut f|f.write_all(bytes.get_ref())).map_err(|e|e.to_string())
}

pub fn native(path:&Path,verb:Option<&str>)->Result<(),String>{
    use windows::{core::PCWSTR,Win32::{UI::{Shell::*,WindowsAndMessaging::*},Foundation::POINT,System::Com::*}};
    let wide:Vec<_>=path.as_os_str().encode_wide().chain([0]).collect();
    unsafe{
        let initialized=CoInitializeEx(None,COINIT_APARTMENTTHREADED).is_ok();
        let result=(||->windows::core::Result<()>{
            let item:IShellItem=SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()),None)?;
            let menu:IContextMenu=item.BindToHandler(None,&BHID_SFUIObject)?;
            let popup=CreatePopupMenu()?;
            let owner=GetForegroundWindow();
            let result=(||{
                menu.QueryContextMenu(popup,0,1,0x7fff,0)?;
                let mut info=CMINVOKECOMMANDINFO::default();
                info.cbSize=std::mem::size_of_val(&info) as u32;
                info.hwnd=owner;info.nShow=1;
                let command;
                if let Some(v)=verb{
                    command=std::ffi::CString::new(v).unwrap();
                    info.lpVerb=windows::core::PCSTR(command.as_ptr().cast());
                }else{
                    let mut point=POINT::default();GetCursorPos(&mut point)?;
                    let id=TrackPopupMenu(popup,TPM_RETURNCMD|TPM_RIGHTBUTTON,point.x,point.y,0,owner,None).0;
                    if id==0{return Ok(());}
                    info.lpVerb=windows::core::PCSTR((id-1) as usize as *const u8);
                }
                menu.InvokeCommand(&info)
            })();
            let _=DestroyMenu(popup);
            result
        })();
        if initialized{CoUninitialize();}
        result.map_err(|e|format!("Windows action unavailable. {e}"))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn tags_and_legacy_settings(){
        let mut prefs:Preferences=serde_json::from_str(r#"{"size":4,"restore":true}"#).unwrap();
        assert!(prefs.explorer&&prefs.restore);
        assert_eq!(prefs.size,4);
        let path=PathBuf::from(r"C:\Orbit sample\blue.txt");
        prefs.tags.insert(path.clone(),4);
        let decoded:Preferences=serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(decoded.tags[&path],4);
    }
    #[test]
    fn archive_and_convert_keep_originals(){
        let tmp=env::temp_dir().join(format!("orbit-export-{}",std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let input=tmp.join("test [1] & 'two'.png");
        let output=tmp.join("converted.bmp");
        let archive=tmp.join("sample.zip");
        image::RgbImage::new(12,8).save(&input).unwrap();
        convert(input.clone(),output.clone(),image::ImageFormat::Bmp).unwrap();
        assert_eq!(image::image_dimensions(&output).unwrap(),(12,8));
        assert!(convert(input.clone(),output.clone(),image::ImageFormat::Bmp).is_err());
        assert!(compress(vec![tmp.clone()],archive.clone()).is_err());
        compress(vec![input.clone(),output.clone()],archive.clone()).unwrap();
        assert!(fs::read(&archive).unwrap().starts_with(b"PK"));
        assert!(compress(vec![input.clone()],archive.clone()).is_err());
        for file in [input,output,archive]{fs::remove_file(file).unwrap();}
        fs::remove_dir(tmp).unwrap();
    }
    #[test]
    fn shell_path_lists(){
        assert_eq!(shell("$p.Count",&[]).unwrap(),"0");
        let p=PathBuf::from(r"C:\Example [x] & $name\café.txt");
        assert_eq!(shell("$p[0]",std::slice::from_ref(&p)).unwrap(),p.to_string_lossy());
    }
    #[test]
    fn discover_windows_locations(){
        let _=locations().unwrap();
    }
}
#[cfg(test)]
#[test]
fn time_native_bin_read(){
    let start=std::time::Instant::now();
    let rows=native_rows().unwrap();
    let native=start.elapsed();
    let start=std::time::Instant::now();
    let legacy=shell_recycle(vec![]).unwrap();
    let message=format!("Hosted Windows bin read ({} native, {} legacy items): native {:.1} ms, PowerShell {:.1} ms. Runner only.",rows.len(),legacy.len(),native.as_secs_f64()*1000.,start.elapsed().as_secs_f64()*1000.);
    println!("{message}");
    if let Ok(path)=env::var("GITHUB_STEP_SUMMARY"){
        use std::io::Write;
        writeln!(fs::OpenOptions::new().append(true).open(path).unwrap(),"{message}").unwrap();
    }
}
