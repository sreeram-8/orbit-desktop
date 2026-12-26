use super::*;
use std::{mem::{size_of, zeroed}, os::windows::ffi::OsStrExt, path::Path, ptr::null_mut};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON}, WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL}},
};

pub fn load(ctx: &Context, path: &Path) -> Option<TextureHandle> {
    shell_icon(ctx, path, 0)
}

pub fn by_type(ctx: &Context, kind: &str) -> Option<TextureHandle> {
    use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY,FILE_ATTRIBUTE_NORMAL};
    if kind=="Folder" { return shell_icon(ctx,Path::new("Folder"),FILE_ATTRIBUTE_DIRECTORY); }
    let name=format!("item.{kind}");
    shell_icon(ctx,Path::new(&name),FILE_ATTRIBUTE_NORMAL)
}

fn shell_icon(ctx: &Context, path: &Path, attributes:u32) -> Option<TextureHandle> {
    if path.as_os_str().is_empty() { return None; }
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    unsafe {
        let mut info: SHFILEINFOW = zeroed();
        let mut flags=SHGFI_ICON | SHGFI_LARGEICON;
        if attributes!=0 { flags |= windows_sys::Win32::UI::Shell::SHGFI_USEFILEATTRIBUTES; }
        if SHGetFileInfoW(wide.as_ptr(), attributes, &mut info, size_of::<SHFILEINFOW>() as u32,
            flags) == 0 { return None; }
        draw_icon(ctx,path,info.hIcon,32)
    }
}

unsafe fn draw_icon(ctx:&Context,path:&Path,icon:windows_sys::Win32::UI::WindowsAndMessaging::HICON,side:i32)->Option<TextureHandle>{
        let len=(side*side*4) as usize;
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() { DestroyIcon(icon); return None; }
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = side;
        bmi.bmiHeader.biHeight = -side;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let mut texture = None;
        if !bitmap.is_null() {
            let old = SelectObject(dc, bitmap);
            bits.cast::<u8>().write_bytes(0, len);
            if DrawIconEx(dc, 0, 0, icon, side, side, 0, null_mut(), DI_NORMAL) != 0 {
                GdiFlush();
                let mut pixels = std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec();
                if pixels.chunks_exact(4).any(|p| p[3] > 0) {
                    for pixel in pixels.chunks_exact_mut(4) { pixel.swap(0, 2); }
                    texture = Some(ctx.load_texture(path.display().to_string(),
                        ColorImage::from_rgba_premultiplied([side as usize,side as usize], &pixels), TextureOptions::LINEAR));
                }
            }
            SelectObject(dc, old);
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        DestroyIcon(icon);
        texture
    }

const ART:i32=192;

#[link(name="user32")]
extern "system" {
    fn PrivateExtractIconsW(file:*const u16,index:i32,x:i32,y:i32,icon:*mut windows_sys::Win32::UI::WindowsAndMessaging::HICON,id:*mut u32,count:u32,flags:u32)->u32;
}
#[link(name="kernel32")]
extern "system" {
    fn ExpandEnvironmentStringsW(input:*const u16,out:*mut u16,len:u32)->u32;
    fn GetPrivateProfileStringW(section:*const u16,key:*const u16,default:*const u16,out:*mut u16,len:u32,file:*const u16)->u32;
}

fn folder_resource(dir:&Path)->Option<(std::path::PathBuf,i32)>{
    use std::os::windows::ffi::OsStringExt;
    let ini=dir.join("desktop.ini");
    if !ini.is_file(){return None;}
    let file:Vec<_>=ini.as_os_str().encode_wide().chain([0]).collect();
    let section:Vec<_>=".ShellClassInfo\0".encode_utf16().collect();
    let read=|key:&str|{
        let key:Vec<_>=key.encode_utf16().chain([0]).collect();
        let mut buf=vec![0u16;32768];
        let n=unsafe{GetPrivateProfileStringW(section.as_ptr(),key.as_ptr(),std::ptr::null(),buf.as_mut_ptr(),buf.len() as u32,file.as_ptr())};
        String::from_utf16_lossy(&buf[..n as usize])
    };
    let value=read("IconResource");
    let (name,index)=if value.is_empty(){
        (read("IconFile"),read("IconIndex").trim().parse().unwrap_or(0))
    }else if let Some((p,i))=value.rsplit_once(',').and_then(|(p,i)|i.trim().parse::<i32>().ok().map(|n|(p,n))){
        (p.to_string(),i)
    }else{(value,0)};
    let name=name.trim().trim_start_matches('@').trim_matches('"');
    if name.is_empty(){return None;}
    let input:Vec<_>=name.encode_utf16().chain([0]).collect();
    let mut buf=vec![0u16;32768];
    let n=unsafe{ExpandEnvironmentStringsW(input.as_ptr(),buf.as_mut_ptr(),buf.len() as u32)} as usize;
    if n<2||n>buf.len(){return None;}
    let path=dir.join(std::ffi::OsString::from_wide(&buf[..n-1]));
    if !matches!(path.components().next(),Some(std::path::Component::Prefix(p)) if matches!(p.kind(),std::path::Prefix::Disk(_))){return None;}
    Some((path,index))
}

fn custom_folder(ctx:&Context,path:&Path)->Option<TextureHandle>{
    let (resource,index)=folder_resource(path)?;
    let wide:Vec<_>=resource.as_os_str().encode_wide().chain([0]).collect();
    let mut icon=null_mut();
    unsafe{
        if PrivateExtractIconsW(wide.as_ptr(),index,ART,ART,&mut icon,null_mut(),1,0)!=1||icon.is_null(){return None;}
        draw_icon(ctx,path,icon,ART)
    }
}

fn large_shell(ctx:&Context,path:&Path)->Option<TextureHandle>{
    use windows::{core::PCWSTR,Win32::{Foundation::SIZE,UI::Shell::{SHCreateItemFromParsingName,IShellItemImageFactory,SIIGBF_ICONONLY,SIIGBF_BIGGERSIZEOK}}};
    let wide:Vec<_>=path.as_os_str().encode_wide().chain([0]).collect();
    unsafe{
        let factory:IShellItemImageFactory=SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()),None).ok()?;
        let bitmap=factory.GetImage(SIZE{cx:ART,cy:ART},SIIGBF_ICONONLY|SIIGBF_BIGGERSIZEOK).ok()?;
        let handle=bitmap.0 as _;
        let mut obj:BITMAP=zeroed();
        let got=GetObjectW(handle,size_of::<BITMAP>() as i32,(&mut obj as *mut BITMAP).cast());
        let (w,h)=(obj.bmWidth,obj.bmHeight);
        if got==0||!(1..=512).contains(&w)||!(1..=512).contains(&h){DeleteObject(handle);return None;}
        let mut bmi:BITMAPINFO=zeroed();
        bmi.bmiHeader.biSize=size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth=w;
        bmi.bmiHeader.biHeight=-h;
        bmi.bmiHeader.biPlanes=1;
        bmi.bmiHeader.biBitCount=32;
        let mut pixels=vec![0u8;(w*h*4) as usize];
        let dc=CreateCompatibleDC(null_mut());
        if dc.is_null(){DeleteObject(handle);return None;}
        let rows=GetDIBits(dc,handle,0,h as u32,pixels.as_mut_ptr().cast(),&mut bmi,DIB_RGB_COLORS);
        DeleteDC(dc);
        DeleteObject(handle);
        if rows!=h||!pixels.chunks_exact(4).any(|p|p[3]!=0){return None;}
        for p in pixels.chunks_exact_mut(4){p.swap(0,2);}
        Some(ctx.load_texture("Windows artwork",ColorImage::from_rgba_premultiplied([w as usize,h as usize],&pixels),TextureOptions::LINEAR))
    }
}

// Called only from an icon worker. Release shell interfaces before leaving the apartment.
pub fn file_art(ctx:&Context,path:&Path)->Option<TextureHandle>{
    use windows::Win32::System::Com::{CoInitializeEx,CoUninitialize,COINIT_APARTMENTTHREADED};
    let initialized=unsafe{CoInitializeEx(None,COINIT_APARTMENTTHREADED)}.is_ok();
    let result=if path.is_dir(){custom_folder(ctx,path)}else{None}
        .or_else(||large_shell(ctx,path)).or_else(||load(ctx,path));
    if initialized{unsafe{CoUninitialize();}}
    result
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn windows_shortcut_artwork(){
        let Some(link)=std::env::var_os("ORBIT_TEST_LINK") else{return;};
        let ctx=Context::default();
        let icon=file_art(&ctx,Path::new(&link)).expect("Windows shortcut artwork");
        assert!(icon.size()[0]>=64,"Shortcut returned only {:?}",icon.size());
    }
    #[test]
    fn folder_icon_settings(){
        let dir=std::env::temp_dir().join(format!("orbit-icons-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ini=dir.join("desktop.ini");
        std::fs::write(&ini,"[.ShellClassInfo]\r\nIconResource=art,blue.ico,-42\r\n").unwrap();
        assert_eq!(folder_resource(&dir),Some((dir.join("art,blue.ico"),-42)));
        std::fs::write(&ini,"[.ShellClassInfo]\r\nIconFile=custom.ico\r\nIconIndex=3\r\n").unwrap();
        assert_eq!(folder_resource(&dir),Some((dir.join("custom.ico"),3)));
        std::fs::remove_file(ini).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
