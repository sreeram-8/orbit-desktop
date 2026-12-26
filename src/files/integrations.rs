use super::*;
use std::os::windows::{process::CommandExt,ffi::OsStrExt};
use serde::Deserialize;

// Only fixed scripts run. Paths travel as data, never PowerShell source.
fn shell(code:&str,paths:&[PathBuf])->Result<String,String>{
    let exe=PathBuf::from(env::var_os("SystemRoot").ok_or("Missing Windows folder")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let input=serde_json::to_string(paths).map_err(|e|e.to_string())?;
    if input.len()>24000{return Err("Select fewer items at once".into());}
    let script=format!("$ErrorActionPreference='Stop';[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false);$p=@(ConvertFrom-Json -InputObject $env:ORBIT_INPUT);{code}");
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
$pins=@(foreach($i in $q.Items()){
 if($i.IsFolder -and $i.IsFileSystem){
  $verbs=@($i.Verbs() | ForEach-Object { $_.Name.Replace('&','') })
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
pub struct Deleted{pub name:String,pub origin:String,pub date:String,pub size:String,pub id:PathBuf}
pub fn recycle(restore:Option<PathBuf>)->Result<Vec<Deleted>,String>{
    let data=shell(r#"
$b=(New-Object -ComObject Shell.Application).Namespace(10)
if(!$b){throw 'Recycle Bin unavailable'}
if($p.Count){
 $item=$b.Items() | Where-Object {$_.Path -eq $p[0]} | Select-Object -First 1
 if(!$item){throw 'Item no longer available'}
 $item.InvokeVerb('undelete')
 Start-Sleep -Milliseconds 400
}
$rows=@(foreach($i in $b.Items()){
 @{name=[string]$i.Name;origin=[string]$b.GetDetailsOf($i,1);date=[string]$b.GetDetailsOf($i,2);size=[string]$b.GetDetailsOf($i,3);id=[string]$i.Path}
})
ConvertTo-Json -Compress -InputObject $rows
"#,&restore.into_iter().collect::<Vec<_>>())?;
    serde_json::from_str(&data).map_err(|e|e.to_string())
}
pub fn compress(mut paths:Vec<PathBuf>,out:PathBuf)->Result<(),String>{
    if out.exists()||paths.iter().any(|p|out.starts_with(p)){return Err("Choose a new ZIP outside the source folder".into());}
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
                menu.QueryContextMenu(popup,0,1,0x7fff,0).ok()?;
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
