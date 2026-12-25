use std::{ffi::{OsStr, OsString}, os::windows::ffi::{OsStrExt, OsStringExt}, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::{
    Foundation::{BOOL, HWND, LPARAM, RECT},
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
    Storage::FileSystem::GetLogicalDrives,
    System::Threading::*,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
};

pub struct Window {
    pub id: HWND,
    pub pid: u32,
    pub title: String,
    pub path: PathBuf,
    pub active: bool,
    pub minimized: bool,
}

pub fn open(path: &OsStr) -> Result<(), String> {
    let wide: Vec<_> = path.encode_wide().chain([0]).collect();
    let code = unsafe { ShellExecuteW(null_mut(), null_mut(), wide.as_ptr(), null_mut(), null_mut(), SW_SHOWNORMAL) } as isize;
    if code <= 32 { Err(format!("Could not open {} (Windows code {code})", path.to_string_lossy())) } else { Ok(()) }
}

pub fn drives() -> Vec<PathBuf> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26).filter(|i| mask & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char))).collect()
}

pub fn place(name: &str) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Shell::*;
    let id = match name {
        "Desktop" => CSIDL_DESKTOPDIRECTORY,
        "Documents" => CSIDL_PERSONAL,
        "Pictures" => CSIDL_MYPICTURES,
        "Videos" => CSIDL_MYVIDEO,
        "Music" => CSIDL_MYMUSIC,
        _ => return None,
    };
    let mut buffer = [0u16; 260];
    let result = unsafe {
        SHGetFolderPathW(null_mut(), id as i32, null_mut(), 0, buffer.as_mut_ptr())
    };
    if result != 0 { return None; }
    let end = buffer.iter().position(|&c| c == 0)?;
    Some(OsString::from_wide(&buffer[..end]).into())
}

pub fn work_area() -> Option<RECT> {
    let mut r: RECT = unsafe { std::mem::zeroed() };
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0) };
    (ok != 0).then_some(r)
}

unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> BOOL {
    if IsWindowVisible(hwnd) == 0 || GetWindowTextLengthW(hwnd) == 0 { return 1; }
    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if style & WS_EX_TOOLWINDOW != 0 || (!GetWindow(hwnd, GW_OWNER).is_null() && style & WS_EX_APPWINDOW == 0) { return 1; }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast(), 4);
    if cloaked != 0 { return 1; }
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == std::process::id() { return 1; }
    let mut buf = [0u16; 1024];
    let n = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    if n <= 0 { return 1; }
    let title = String::from_utf16_lossy(&buf[..n as usize]);
    if title == "Program Manager" { return 1; }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    let mut path = PathBuf::new();
    if !handle.is_null() {
        let mut size = buf.len() as u32;
        if QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) != 0 {
            path = OsString::from_wide(&buf[..size as usize]).into();
        }
        windows_sys::Win32::Foundation::CloseHandle(handle);
    }
    // EnumWindows calls this synchronously while the vector lives on the caller's stack.
    (*(data as *mut Vec<Window>)).push(Window {
        id: hwnd, pid, title, path, active: hwnd == GetForegroundWindow(), minimized: IsIconic(hwnd) != 0,
    });
    1
}

pub fn windows() -> Vec<Window> {
    let mut list = Vec::<Window>::new();
    unsafe { EnumWindows(Some(visit), &mut list as *mut _ as LPARAM); }
    list.sort_by_key(|w| (w.pid, w.id as usize));
    list
}

pub fn switch(w: &Window) {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(w.id, &mut pid);
        if pid != w.pid { return; }
        if w.active { ShowWindowAsync(w.id, SW_MINIMIZE); }
        else {
            if IsIconic(w.id) != 0 { ShowWindowAsync(w.id, SW_RESTORE); }
            SetForegroundWindow(w.id);
        }
    }
}
