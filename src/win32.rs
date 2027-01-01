
#![allow(non_snake_case, non_camel_case_types, dead_code)]

#[cfg(windows)]
mod imp {
    use std::ffi::{OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::ptr;

    pub type HANDLE = isize;
    pub type DWORD = u32;
    pub type WORD = u16;
    pub type BOOL = i32;
    pub type WCHAR = u16;
    pub type UINT = u32;

    pub const INVALID_HANDLE_VALUE: HANDLE = -1;
    pub const STD_INPUT_HANDLE: DWORD = 0xFFFF_FFF6;
    pub const STD_OUTPUT_HANDLE: DWORD = 0xFFFF_FFF5;
    pub const STD_ERROR_HANDLE: DWORD = 0xFFFF_FFF4;

    pub const ENABLE_VIRTUAL_TERMINAL_PROCESSING: DWORD = 0x0004;
    pub const ENABLE_PROCESSED_OUTPUT: DWORD = 0x0001;
    pub const ENABLE_WINDOW_INPUT: DWORD = 0x0008;
    pub const ENABLE_EXTENDED_FLAGS: DWORD = 0x0080;

    pub const FILE_ATTRIBUTE_READONLY: DWORD = 0x01;
    pub const FILE_ATTRIBUTE_HIDDEN: DWORD = 0x02;
    pub const FILE_ATTRIBUTE_SYSTEM: DWORD = 0x04;
    pub const FILE_ATTRIBUTE_DIRECTORY: DWORD = 0x10;
    pub const FILE_ATTRIBUTE_ARCHIVE: DWORD = 0x20;
    pub const INVALID_FILE_ATTRIBUTES: DWORD = 0xFFFF_FFFF;

    pub const KEY_EVENT: WORD = 0x0001;
    pub const VK_BACK: WORD = 0x08;
    pub const VK_TAB: WORD = 0x09;
    pub const VK_RETURN: WORD = 0x0D;
    pub const VK_ESCAPE: WORD = 0x1B;
    pub const VK_END: WORD = 0x23;
    pub const VK_HOME: WORD = 0x24;
    pub const VK_LEFT: WORD = 0x25;
    pub const VK_UP: WORD = 0x26;
    pub const VK_RIGHT: WORD = 0x27;
    pub const VK_DOWN: WORD = 0x28;
    pub const VK_DELETE: WORD = 0x2E;

    pub const LEFT_CTRL_PRESSED: DWORD = 0x0008;
    pub const RIGHT_CTRL_PRESSED: DWORD = 0x0004;
    pub const SHIFT_PRESSED: DWORD = 0x0010;

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    pub struct COORD {
        pub X: i16,
        pub Y: i16,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    pub struct SMALL_RECT {
        pub Left: i16,
        pub Top: i16,
        pub Right: i16,
        pub Bottom: i16,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    pub struct CONSOLE_SCREEN_BUFFER_INFO {
        pub dwSize: COORD,
        pub dwCursorPosition: COORD,
        pub wAttributes: WORD,
        pub srWindow: SMALL_RECT,
        pub dwMaximumWindowSize: COORD,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct KEY_EVENT_RECORD {
        pub bKeyDown: BOOL,
        pub wRepeatCount: WORD,
        pub wVirtualKeyCode: WORD,
        pub wVirtualScanCode: WORD,
        pub UnicodeChar: WCHAR,
        pub dwControlKeyState: DWORD,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    pub union INPUT_EVENT_UNION {
        pub KeyEvent: KEY_EVENT_RECORD,
        pub _pad: [u8; 16],
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct INPUT_RECORD {
        pub EventType: WORD,
        pub Event: INPUT_EVENT_UNION,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct SYSTEMTIME {
        pub wYear: WORD,
        pub wMonth: WORD,
        pub wDayOfWeek: WORD,
        pub wDay: WORD,
        pub wHour: WORD,
        pub wMinute: WORD,
        pub wSecond: WORD,
        pub wMilliseconds: WORD,
    }

    #[repr(C)]
    #[derive(Copy, Clone, Default)]
    pub struct MEMORYSTATUSEX {
        pub dwLength: DWORD,
        pub dwMemoryLoad: DWORD,
        pub ullTotalPhys: u64,
        pub ullAvailPhys: u64,
        pub ullTotalPageFile: u64,
        pub ullAvailPageFile: u64,
        pub ullTotalVirtual: u64,
        pub ullAvailVirtual: u64,
        pub ullAvailExtendedVirtual: u64,
    }

    #[repr(C)]
    #[derive(Copy, Clone)]
    pub struct SYSTEM_INFO {
        pub wProcessorArchitecture: WORD,
        pub wReserved: WORD,
        pub dwPageSize: DWORD,
        pub lpMinimumApplicationAddress: *mut std::ffi::c_void,
        pub lpMaximumApplicationAddress: *mut std::ffi::c_void,
        pub dwActiveProcessorMask: usize,
        pub dwNumberOfProcessors: DWORD,
        pub dwProcessorType: DWORD,
        pub dwAllocationGranularity: DWORD,
        pub wProcessorLevel: WORD,
        pub wProcessorRevision: WORD,
    }

    pub type HKEY = isize;
    pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002u32 as i32 as isize;
    pub const KEY_READ: DWORD = 0x20019;

    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegOpenKeyExW(
            hKey: HKEY,
            lpSubKey: *const WCHAR,
            ulOptions: DWORD,
            samDesired: DWORD,
            phkResult: *mut HKEY,
        ) -> i32;
        pub fn RegQueryValueExW(
            hKey: HKEY,
            lpValueName: *const WCHAR,
            lpReserved: *mut DWORD,
            lpType: *mut DWORD,
            lpData: *mut u8,
            lpcbData: *mut DWORD,
        ) -> i32;
        pub fn RegCloseKey(hKey: HKEY) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetStdHandle(nStdHandle: DWORD) -> HANDLE;
        pub fn GetConsoleMode(hConsoleHandle: HANDLE, lpMode: *mut DWORD) -> BOOL;
        pub fn SetConsoleMode(hConsoleHandle: HANDLE, dwMode: DWORD) -> BOOL;
        pub fn SetConsoleTitleW(lpConsoleTitle: *const WCHAR) -> BOOL;
        pub fn GetConsoleScreenBufferInfo(
            hConsoleOutput: HANDLE,
            lpConsoleScreenBufferInfo: *mut CONSOLE_SCREEN_BUFFER_INFO,
        ) -> BOOL;
        pub fn FillConsoleOutputCharacterW(
            hConsoleOutput: HANDLE,
            cCharacter: WCHAR,
            nLength: DWORD,
            dwWriteCoord: COORD,
            lpNumberOfCharsWritten: *mut DWORD,
        ) -> BOOL;
        pub fn FillConsoleOutputAttribute(
            hConsoleOutput: HANDLE,
            wAttribute: WORD,
            nLength: DWORD,
            dwWriteCoord: COORD,
            lpNumberOfAttrsWritten: *mut DWORD,
        ) -> BOOL;
        pub fn SetConsoleCursorPosition(hConsoleOutput: HANDLE, dwCursorPosition: COORD) -> BOOL;
        pub fn SetConsoleTextAttribute(hConsoleOutput: HANDLE, wAttributes: WORD) -> BOOL;
        pub fn GetConsoleOutputCP() -> UINT;
        pub fn SetConsoleOutputCP(wCodePageID: UINT) -> BOOL;
        pub fn SetConsoleCP(wCodePageID: UINT) -> BOOL;
        pub fn ReadConsoleInputW(
            hConsoleInput: HANDLE,
            lpBuffer: *mut INPUT_RECORD,
            nLength: DWORD,
            lpNumberOfEventsRead: *mut DWORD,
        ) -> BOOL;
        pub fn GetDiskFreeSpaceExW(
            lpDirectoryName: *const WCHAR,
            lpFreeBytesAvailableToCaller: *mut u64,
            lpTotalNumberOfBytes: *mut u64,
            lpTotalNumberOfFreeBytes: *mut u64,
        ) -> BOOL;
        pub fn GetVolumeInformationW(
            lpRootPathName: *const WCHAR,
            lpVolumeNameBuffer: *mut WCHAR,
            nVolumeNameSize: DWORD,
            lpVolumeSerialNumber: *mut DWORD,
            lpMaximumComponentLength: *mut DWORD,
            lpFileSystemFlags: *mut DWORD,
            lpFileSystemNameBuffer: *mut WCHAR,
            nFileSystemNameSize: DWORD,
        ) -> BOOL;
        pub fn GetFileAttributesW(lpFileName: *const WCHAR) -> DWORD;
        pub fn SetFileAttributesW(lpFileName: *const WCHAR, dwFileAttributes: DWORD) -> BOOL;
        pub fn GetLocalTime(lpSystemTime: *mut SYSTEMTIME);
        pub fn GetTickCount64() -> u64;
        pub fn GlobalMemoryStatusEx(lpBuffer: *mut MEMORYSTATUSEX) -> BOOL;
        pub fn GetSystemInfo(lpSystemInfo: *mut SYSTEM_INFO);
        pub fn GetComputerNameW(lpBuffer: *mut WCHAR, nSize: *mut DWORD) -> BOOL;
        pub fn CreateHardLinkW(
            lpFileName: *const WCHAR,
            lpExistingFileName: *const WCHAR,
            lpSecurityAttributes: *mut std::ffi::c_void,
        ) -> BOOL;
        pub fn SetConsoleCtrlHandler(
            handler: Option<extern "system" fn(DWORD) -> BOOL>,
            add: BOOL,
        ) -> BOOL;
        fn GlobalLock(hMem: isize) -> *const u16;
        fn GlobalUnlock(hMem: isize) -> BOOL;
        fn LoadLibraryA(lpLibFileName: *const u8) -> HANDLE;
        fn GetProcAddress(hModule: HANDLE, lpProcName: *const u8) -> *const std::ffi::c_void;
    }

    pub fn read_clipboard_text() -> Option<String> {
        const CF_UNICODETEXT: UINT = 13;
        type OpenClipboardFn = extern "system" fn(HANDLE) -> BOOL;
        type CloseClipboardFn = extern "system" fn() -> BOOL;
        type GetClipboardDataFn = extern "system" fn(UINT) -> isize;
        unsafe {
            let hmod = LoadLibraryA(b"user32.dll\0".as_ptr());
            if hmod == 0 {
                return None;
            }
            let p_open = GetProcAddress(hmod, b"OpenClipboard\0".as_ptr());
            let p_close = GetProcAddress(hmod, b"CloseClipboard\0".as_ptr());
            let p_get = GetProcAddress(hmod, b"GetClipboardData\0".as_ptr());
            if p_open.is_null() || p_close.is_null() || p_get.is_null() {
                return None;
            }
            let open_cb: OpenClipboardFn = std::mem::transmute(p_open);
            let close_cb: CloseClipboardFn = std::mem::transmute(p_close);
            let get_cb: GetClipboardDataFn = std::mem::transmute(p_get);

            if open_cb(0) == 0 {
                return None;
            }
            let mut result = None;
            let hdata = get_cb(CF_UNICODETEXT);
            if hdata != 0 {
                let ptr = GlobalLock(hdata);
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    result = Some(OsString::from_wide(slice).to_string_lossy().into_owned());
                    GlobalUnlock(hdata);
                }
            }
            close_cb();
            result
        }
    }

    fn to_wide(s: &OsStr) -> Vec<WCHAR> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn is_tty_handle(std_handle_id: DWORD) -> bool {
        unsafe {
            let h = GetStdHandle(std_handle_id);
            if h == 0 || h == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut mode: DWORD = 0;
            GetConsoleMode(h, &mut mode) != 0
        }
    }

    pub fn enable_vt_mode() -> bool {
        unsafe {
            let mut ok = false;
            for id in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                let h = GetStdHandle(id);
                if h != 0 && h != INVALID_HANDLE_VALUE {
                    let mut mode: DWORD = 0;
                    if GetConsoleMode(h, &mut mode) != 0 {
                        if SetConsoleMode(
                            h,
                            mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING | ENABLE_PROCESSED_OUTPUT,
                        ) != 0
                        {
                            ok = true;
                        }
                    }
                }
            }
            ok
        }
    }

    pub fn install_ctrl_c_handler() {
        extern "system" fn handler(ctrl_type: DWORD) -> BOOL {
            if ctrl_type == 0 {
                1
            } else {
                0
            }
        }
        unsafe {
            SetConsoleCtrlHandler(Some(handler), 1);
        }
    }

    pub fn set_console_title(title: &str) {
        let wide = to_wide(OsStr::new(title));
        unsafe {
            SetConsoleTitleW(wide.as_ptr());
        }
    }

    pub fn console_size() -> (usize, usize) {
        unsafe {
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            if h == 0 || h == INVALID_HANDLE_VALUE {
                return (120, 30);
            }
            let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
            if GetConsoleScreenBufferInfo(h, &mut info) != 0 {
                let cols = (info.srWindow.Right - info.srWindow.Left + 1).max(1) as usize;
                let rows = (info.srWindow.Bottom - info.srWindow.Top + 1).max(1) as usize;
                (cols, rows)
            } else {
                (120, 30)
            }
        }
    }

    pub fn clear_screen() {
        unsafe {
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            if h == 0 || h == INVALID_HANDLE_VALUE {
                return;
            }
            let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
            if GetConsoleScreenBufferInfo(h, &mut info) == 0 {
                return;
            }
            let cells = (info.dwSize.X as DWORD).saturating_mul(info.dwSize.Y as DWORD);
            let origin = COORD { X: 0, Y: 0 };
            let mut written: DWORD = 0;
            FillConsoleOutputCharacterW(h, b' ' as WCHAR, cells, origin, &mut written);
            FillConsoleOutputAttribute(h, info.wAttributes, cells, origin, &mut written);
            SetConsoleCursorPosition(h, origin);
        }
    }

    pub fn set_console_color_attr(attr: u16) -> bool {
        unsafe {
            let h = GetStdHandle(STD_OUTPUT_HANDLE);
            if h == 0 || h == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
            if GetConsoleScreenBufferInfo(h, &mut info) == 0 {
                return false;
            }
            SetConsoleTextAttribute(h, attr);
            let cells = (info.dwSize.X as DWORD).saturating_mul(info.dwSize.Y as DWORD);
            let mut written: DWORD = 0;
            FillConsoleOutputAttribute(h, attr, cells, COORD { X: 0, Y: 0 }, &mut written);
            true
        }
    }

    pub fn get_output_cp() -> u32 {
        unsafe { GetConsoleOutputCP() }
    }

    pub fn set_code_page(cp: u32) -> bool {
        unsafe { SetConsoleOutputCP(cp) != 0 && SetConsoleCP(cp) != 0 }
    }

    pub fn get_disk_free_space(root: &str) -> Option<(u64, u64)> {
        let wide = to_wide(OsStr::new(root));
        let mut avail = 0u64;
        let mut total = 0u64;
        let mut free = 0u64;
        unsafe {
            if GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, &mut total, &mut free) != 0 {
                Some((free, total))
            } else {
                None
            }
        }
    }

    pub fn get_volume_info(root: &str) -> Option<(String, u32, String)> {
        let wide = to_wide(OsStr::new(root));
        let mut label_buf = [0u16; 261];
        let mut fs_buf = [0u16; 261];
        let mut serial: DWORD = 0;
        let mut max_comp: DWORD = 0;
        let mut flags: DWORD = 0;
        unsafe {
            if GetVolumeInformationW(
                wide.as_ptr(),
                label_buf.as_mut_ptr(),
                label_buf.len() as DWORD,
                &mut serial,
                &mut max_comp,
                &mut flags,
                fs_buf.as_mut_ptr(),
                fs_buf.len() as DWORD,
            ) != 0
            {
                let label_len = label_buf.iter().position(|&c| c == 0).unwrap_or(0);
                let fs_len = fs_buf.iter().position(|&c| c == 0).unwrap_or(0);
                let label = OsString::from_wide(&label_buf[..label_len])
                    .to_string_lossy()
                    .into_owned();
                let fs = OsString::from_wide(&fs_buf[..fs_len])
                    .to_string_lossy()
                    .into_owned();
                Some((label, serial, fs))
            } else {
                None
            }
        }
    }

    pub fn get_file_attributes(path: &std::path::Path) -> Option<u32> {
        let wide = to_wide(path.as_os_str());
        unsafe {
            let attr = GetFileAttributesW(wide.as_ptr());
            if attr == INVALID_FILE_ATTRIBUTES {
                None
            } else {
                Some(attr)
            }
        }
    }

    pub fn set_file_attributes(path: &std::path::Path, attr: u32) -> bool {
        let wide = to_wide(path.as_os_str());
        unsafe { SetFileAttributesW(wide.as_ptr(), attr) != 0 }
    }

    pub fn create_hard_link(link: &std::path::Path, target: &std::path::Path) -> bool {
        let wide_link = to_wide(link.as_os_str());
        let wide_target = to_wide(target.as_os_str());
        unsafe { CreateHardLinkW(wide_link.as_ptr(), wide_target.as_ptr(), ptr::null_mut()) != 0 }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct LocalTime {
        pub year: u16,
        pub month: u16,
        pub weekday: u16,
        pub day: u16,
        pub hour: u16,
        pub minute: u16,
        pub second: u16,
        pub millis: u16,
    }

    pub fn local_time() -> LocalTime {
        let mut st = SYSTEMTIME {
            wYear: 0,
            wMonth: 0,
            wDayOfWeek: 0,
            wDay: 0,
            wHour: 0,
            wMinute: 0,
            wSecond: 0,
            wMilliseconds: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        LocalTime {
            year: st.wYear,
            month: st.wMonth,
            weekday: st.wDayOfWeek,
            day: st.wDay,
            hour: st.wHour,
            minute: st.wMinute,
            second: st.wSecond,
            millis: st.wMilliseconds,
        }
    }

    pub fn computer_name() -> String {
        let mut buf = [0u16; 256];
        let mut len: DWORD = buf.len() as DWORD;
        unsafe {
            if GetComputerNameW(buf.as_mut_ptr(), &mut len) != 0 {
                OsString::from_wide(&buf[..len as usize])
                    .to_string_lossy()
                    .into_owned()
            } else {
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "LOCALHOST".into())
            }
        }
    }

    pub fn reg_read_string(subkey: &str, value_name: &str) -> Option<String> {
        let wide_sub = to_wide(OsStr::new(subkey));
        let wide_val = to_wide(OsStr::new(value_name));
        let mut hkey: HKEY = 0;
        unsafe {
            if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide_sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return None;
            }
            let mut size: DWORD = 0;
            let mut reg_type: DWORD = 0;
            let r1 = RegQueryValueExW(
                hkey,
                wide_val.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                ptr::null_mut(),
                &mut size,
            );
            if r1 != 0 || size == 0 {
                RegCloseKey(hkey);
                return None;
            }
            let mut buf = vec![0u8; size as usize];
            let r2 = RegQueryValueExW(
                hkey,
                wide_val.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                buf.as_mut_ptr(),
                &mut size,
            );
            RegCloseKey(hkey);
            if r2 != 0 {
                return None;
            }
            let u16_slice: Vec<u16> = buf
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&w| w != 0)
                .collect();
            Some(OsString::from_wide(&u16_slice).to_string_lossy().into_owned())
        }
    }

    pub fn uptime_secs() -> u64 {
        unsafe { GetTickCount64() / 1000 }
    }

    pub fn memory_info() -> Option<(u64, u64, u32)> {
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as DWORD,
            ..Default::default()
        };
        unsafe {
            if GlobalMemoryStatusEx(&mut ms) != 0 {
                let used = ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys);
                Some((used, ms.ullTotalPhys, ms.dwMemoryLoad))
            } else {
                None
            }
        }
    }

    pub fn cpu_info() -> (String, u32, &'static str) {
        let mut si = unsafe { std::mem::zeroed::<SYSTEM_INFO>() };
        unsafe { GetSystemInfo(&mut si) };
        let arch = match si.wProcessorArchitecture {
            9 => "x86_64",
            12 => "ARM64",
            0 => "x86",
            _ => "unknown",
        };
        let name = reg_read_string(
            "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0",
            "ProcessorNameString",
        )
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".to_string());
        (name, si.dwNumberOfProcessors, arch)
    }

    pub fn reg_read_dword(subkey: &str, value_name: &str) -> Option<u32> {
        let wide_sub = to_wide(OsStr::new(subkey));
        let wide_val = to_wide(OsStr::new(value_name));
        let mut hkey: HKEY = 0;
        unsafe {
            if RegOpenKeyExW(HKEY_LOCAL_MACHINE, wide_sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
                return None;
            }
            let mut val: DWORD = 0;
            let mut size: DWORD = 4;
            let mut reg_type: DWORD = 0;
            let r = RegQueryValueExW(
                hkey,
                wide_val.as_ptr(),
                ptr::null_mut(),
                &mut reg_type,
                (&mut val as *mut DWORD).cast::<u8>(),
                &mut size,
            );
            RegCloseKey(hkey);
            if r == 0 && reg_type == 4 && size == 4 {
                Some(val)
            } else {
                None
            }
        }
    }

    pub fn os_info() -> (String, String, String) {
        let key = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
        let product = reg_read_string(key, "ProductName")
            .unwrap_or_else(|| "Windows".to_string());
        let display = reg_read_string(key, "DisplayVersion")
            .or_else(|| reg_read_string(key, "ReleaseId"))
            .unwrap_or_default();
        let build = reg_read_string(key, "CurrentBuild")
            .or_else(|| reg_read_string(key, "CurrentBuildNumber"))
            .unwrap_or_else(|| "7601".to_string());
        let ubr = reg_read_dword(key, "UBR");
        let build_num: u32 = build.parse().unwrap_or(0);
        let edition = if build_num >= 22000 && product.contains("Windows 10") {
            product.replace("Windows 10", "Windows 11")
        } else {
            product
        };
        let ver_prefix = if build_num >= 10000 {
            "10.0"
        } else if build_num >= 9600 {
            "6.3"
        } else if build_num >= 9200 {
            "6.2"
        } else {
            "6.1"
        };
        let full_build = match ubr {
            Some(u) => format!("{}.{}.{}", ver_prefix, build, u),
            None => format!("{}.{}", ver_prefix, build),
        };
        (edition, display, full_build)
    }

    pub fn windows_version() -> String {
        let (_, _, build) = os_info();
        build
    }

    #[derive(Debug, Clone)]
    pub enum KeyInput {
        Char(char),
        Ctrl(char),
        Backspace,
        CtrlBackspace,
        Delete,
        Enter,
        Tab,
        ShiftTab,
        Escape,
        Left,
        Right,
        CtrlLeft,
        CtrlRight,
        Up,
        Down,
        Home,
        End,
        Other,
    }

    pub struct RawConsoleGuard {
        handle: HANDLE,
        prev_mode: DWORD,
    }

    impl RawConsoleGuard {
        pub fn enter() -> Option<Self> {
            unsafe {
                let h = GetStdHandle(STD_INPUT_HANDLE);
                if h == 0 || h == INVALID_HANDLE_VALUE {
                    return None;
                }
                let mut prev: DWORD = 0;
                if GetConsoleMode(h, &mut prev) == 0 {
                    return None;
                }
                let raw = (prev & !0x0007) | ENABLE_EXTENDED_FLAGS | ENABLE_WINDOW_INPUT;
                if SetConsoleMode(h, raw) == 0 {
                    return None;
                }
                Some(Self {
                    handle: h,
                    prev_mode: prev,
                })
            }
        }
    }

    impl Drop for RawConsoleGuard {
        fn drop(&mut self) {
            unsafe {
                SetConsoleMode(self.handle, self.prev_mode);
            }
        }
    }

    pub fn read_key() -> Option<KeyInput> {
        let mut pending_surrogate: Option<u16> = None;
        unsafe {
            let h = GetStdHandle(STD_INPUT_HANDLE);
            loop {
                let mut rec = std::mem::zeroed::<INPUT_RECORD>();
                let mut read: DWORD = 0;
                if ReadConsoleInputW(h, &mut rec, 1, &mut read) == 0 || read == 0 {
                    return None;
                }
                if rec.EventType != KEY_EVENT {
                    continue;
                }
                let ke = rec.Event.KeyEvent;
                if ke.bKeyDown == 0 {
                    continue;
                }
                let ctrl = (ke.dwControlKeyState & (LEFT_CTRL_PRESSED | RIGHT_CTRL_PRESSED)) != 0;
                let shift = (ke.dwControlKeyState & SHIFT_PRESSED) != 0;
                match ke.wVirtualKeyCode {
                    VK_BACK => {
                        return Some(if ctrl {
                            KeyInput::CtrlBackspace
                        } else {
                            KeyInput::Backspace
                        });
                    }
                    VK_DELETE => return Some(KeyInput::Delete),
                    VK_RETURN => return Some(KeyInput::Enter),
                    VK_TAB => {
                        return Some(if shift {
                            KeyInput::ShiftTab
                        } else {
                            KeyInput::Tab
                        });
                    }
                    VK_ESCAPE => return Some(KeyInput::Escape),
                    VK_LEFT => {
                        return Some(if ctrl {
                            KeyInput::CtrlLeft
                        } else {
                            KeyInput::Left
                        });
                    }
                    VK_RIGHT => {
                        return Some(if ctrl {
                            KeyInput::CtrlRight
                        } else {
                            KeyInput::Right
                        });
                    }
                    VK_UP => return Some(KeyInput::Up),
                    VK_DOWN => return Some(KeyInput::Down),
                    VK_HOME => return Some(KeyInput::Home),
                    VK_END => return Some(KeyInput::End),
                    _ => {}
                }
                let ch = ke.UnicodeChar;
                if ch == 0 {
                    continue;
                }
                if (0xD800..=0xDBFF).contains(&ch) {
                    pending_surrogate = Some(ch);
                    continue;
                }
                if let Some(hi) = pending_surrogate.take() {
                    if (0xDC00..=0xDFFF).contains(&ch) {
                        if let Some(Ok(c)) = char::decode_utf16([hi, ch]).next() {
                            return Some(KeyInput::Char(c));
                        }
                    }
                }
                if ctrl && (1..=26).contains(&ch) {
                    let letter = (b'a' + (ch as u8 - 1)) as char;
                    return Some(KeyInput::Ctrl(letter));
                }
                if ctrl && ch == b'c' as u16 {
                    return Some(KeyInput::Ctrl('c'));
                }
                if let Some(c) = char::from_u32(ch as u32) {
                    return Some(KeyInput::Char(c));
                }
                return Some(KeyInput::Other);
            }
        }
    }
}

#[cfg(windows)]
pub use imp::*;

#[cfg(not(windows))]
mod unix_imp {
    use std::fs;
    use std::io::{self, Write};
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    pub const STD_INPUT_HANDLE: u32 = 0;
    pub const STD_OUTPUT_HANDLE: u32 = 1;
    pub const FILE_ATTRIBUTE_READONLY: u32 = 0x01;
    pub const FILE_ATTRIBUTE_HIDDEN: u32 = 0x02;
    pub const FILE_ATTRIBUTE_SYSTEM: u32 = 0x04;
    pub const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    pub const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x20;

    pub fn is_tty_handle(_id: u32) -> bool {
        true
    }

    pub fn enable_vt_mode() -> bool {
        true
    }

    pub fn install_ctrl_c_handler() {}

    pub fn set_console_title(title: &str) {
        let _ = write!(io::stdout(), "\x1b]0;{}\x07", title);
        let _ = io::stdout().flush();
    }

    pub fn console_size() -> (usize, usize) {
        let cols = std::env::var("COLUMNS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(100);
        let rows = std::env::var("LINES")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(30);
        (cols, rows)
    }

    pub fn clear_screen() {
        let _ = write!(io::stdout(), "\x1b[2J\x1b[H");
        let _ = io::stdout().flush();
    }

    pub fn set_console_color_attr(_attr: u16) -> bool {
        false
    }

    pub fn get_output_cp() -> u32 {
        65001
    }

    pub fn set_code_page(_cp: u32) -> bool {
        true
    }

    pub fn get_disk_free_space(_root: &str) -> Option<(u64, u64)> {
        None
    }

    pub fn get_volume_info(_root: &str) -> Option<(String, u32, String)> {
        Some(("root".to_string(), 0, "ext4".to_string()))
    }

    pub fn get_file_attributes(path: &Path) -> Option<u32> {
        let meta = fs::metadata(path).ok()?;
        let mut attr = 0u32;
        if meta.is_dir() {
            attr |= FILE_ATTRIBUTE_DIRECTORY;
        }
        if meta.permissions().readonly() {
            attr |= FILE_ATTRIBUTE_READONLY;
        }
        if path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.starts_with('.'))
            .unwrap_or(false)
        {
            attr |= FILE_ATTRIBUTE_HIDDEN;
        }
        Some(attr)
    }

    pub fn set_file_attributes(_path: &Path, _attr: u32) -> bool {
        false
    }

    pub fn create_hard_link(link: &Path, target: &Path) -> bool {
        fs::hard_link(target, link).is_ok()
    }

    #[derive(Clone, Copy, Debug)]
    pub struct LocalTime {
        pub year: u16,
        pub month: u16,
        pub weekday: u16,
        pub day: u16,
        pub hour: u16,
        pub minute: u16,
        pub second: u16,
        pub millis: u16,
    }

    pub fn local_time() -> LocalTime {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let days = (secs / 86_400) as i64;
        let tod = secs % 86_400;
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let y = yoe as i64 + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        let weekday = ((days + 4).rem_euclid(7)) as u16;
        LocalTime {
            year: year as u16,
            month: m as u16,
            weekday,
            day: d as u16,
            hour: (tod / 3600) as u16,
            minute: ((tod % 3600) / 60) as u16,
            second: (tod % 60) as u16,
            millis: 0,
        }
    }

    pub fn computer_name() -> String {
        fs::read_to_string("/etc/hostname")
            .map(|s| s.trim().to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| std::env::var("HOSTNAME").ok())
            .unwrap_or_else(|| "linux".to_string())
    }

    pub fn uptime_secs() -> u64 {
        fs::read_to_string("/proc/uptime")
            .ok()
            .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
            .map(|v| v as u64)
            .unwrap_or(0)
    }

    pub fn memory_info() -> Option<(u64, u64, u32)> {
        let txt = fs::read_to_string("/proc/meminfo").ok()?;
        let mut total_kb = 0u64;
        let mut avail_kb = 0u64;
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total_kb = rest.split_whitespace().next()?.parse().ok()?;
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail_kb = rest.split_whitespace().next()?.parse().ok()?;
            }
        }
        if total_kb == 0 {
            return None;
        }
        let used_kb = total_kb.saturating_sub(avail_kb);
        let pct = ((used_kb * 100) / total_kb) as u32;
        Some((used_kb * 1024, total_kb * 1024, pct))
    }

    pub fn cpu_info() -> (String, u32, &'static str) {
        let txt = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let mut name = String::new();
        let mut cores = 0u32;
        for line in txt.lines() {
            if name.is_empty() && line.starts_with("model name") {
                if let Some((_, v)) = line.split_once(':') {
                    name = v.trim().to_string();
                }
            }
            if line.starts_with("processor") {
                cores += 1;
            }
        }
        if name.is_empty() {
            name = "CPU".to_string();
        }
        if cores == 0 {
            cores = 1;
        }
        let arch = if cfg!(target_arch = "aarch64") {
            "ARM64"
        } else {
            "x86_64"
        };
        (name, cores, arch)
    }

    pub fn os_info() -> (String, String, String) {
        let txt = fs::read_to_string("/etc/os-release").unwrap_or_default();
        let mut name = "Linux".to_string();
        let mut ver = String::new();
        for line in txt.lines() {
            if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
                name = v.trim_matches('"').to_string();
            } else if let Some(v) = line.strip_prefix("VERSION_ID=") {
                ver = v.trim_matches('"').to_string();
            }
        }
        let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "Linux".to_string());
        (name, ver, kernel)
    }

    pub fn windows_version() -> String {
        let (name, _, kernel) = os_info();
        format!("{} ({})", name, kernel)
    }

    pub fn read_clipboard_text() -> Option<String> {
        None
    }

    #[derive(Debug, Clone)]
    pub enum KeyInput {
        Char(char),
        Ctrl(char),
        Backspace,
        CtrlBackspace,
        Delete,
        Enter,
        Tab,
        ShiftTab,
        Escape,
        Left,
        Right,
        CtrlLeft,
        CtrlRight,
        Up,
        Down,
        Home,
        End,
        Other,
    }

    pub struct RawConsoleGuard;

    impl RawConsoleGuard {
        pub fn enter() -> Option<Self> {
            None
        }
    }

    pub fn read_key() -> Option<KeyInput> {
        None
    }
}

#[cfg(not(windows))]
pub use unix_imp::*;
