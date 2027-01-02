//! O que o Windows oferece fora da janela: bandeja, avisos, barra de tarefas, uma cópia só, seletor de
//! arquivos, início automático. Tudo por chamadas do próprio sistema.
use crate::ajustes::Place;
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    path::{Path, PathBuf},
    ptr,
    sync::atomic::{AtomicIsize, Ordering},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::GetDiskFreeSpaceExW,
        System::{
            Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW, Power::*,
            Registry::*, Threading::CreateMutexW,
        },
        UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{GUID, HRESULT, w},
};

/// Aviso do ícone da bandeja para a janela principal.
pub const TRAY: u32 = WM_APP + 7;
/// Assinatura das mensagens entre duas cópias do aplicativo.
const MARK: usize = 0x6b61_6936;
static WINDOW: AtomicIsize = AtomicIsize::new(0);

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn copy(to: &mut [u16], s: &str) {
    let mut n = 0;
    // Sem cortar um caractere de dois pedaços ao meio.
    for c in s.chars() {
        if n + c.len_utf16() >= to.len() {
            break;
        }
        n += c.encode_utf16(&mut to[n..]).len();
    }
    to[n..].fill(0);
}
/// Nome próprio de cada pasta de dados. Perfis de teste convivem com o da pessoa.
fn badge() -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::lugar::data().ok().hash(&mut h);
    format!("Desgracaflix-{:016x}", h.finish())
}

// ---- Uma cópia só ----

/// Falso quando outra cópia já estava aberta e recebeu o pedido.
pub fn single(argument: &str) -> bool {
    let name = badge();
    unsafe {
        // O mutex vale até o processo terminar, então ninguém fecha este identificador.
        CreateMutexW(ptr::null(), 0, wide(&format!("Local\\{name}")).as_ptr());
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return argument != "--sair";
        }
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        if let Some(h) = other(&name) {
            let text = argument.as_bytes();
            let data = COPYDATASTRUCT {
                dwData: MARK,
                cbData: text.len().min(8192) as u32,
                lpData: text.as_ptr() as *mut c_void,
            };
            let mut answer = 0;
            unsafe {
                let mut owner = 0;
                GetWindowThreadProcessId(h, &mut owner);
                AllowSetForegroundWindow(owner);
                SendMessageTimeoutW(
                    h,
                    WM_COPYDATA,
                    0,
                    &data as *const _ as LPARAM,
                    SMTO_ABORTIFHUNG,
                    3000,
                    &mut answer,
                );
            }
            return false;
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    // A outra cópia não tem janela. Melhor abrir do que parecer que nada aconteceu.
    argument != "--sair"
}
fn other(name: &str) -> Option<HWND> {
    struct Search {
        name: Vec<u16>,
        found: HWND,
    }
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> i32 {
        unsafe {
            let s = &mut *(p as *mut Search);
            if GetPropW(h, s.name.as_ptr()).is_null() {
                return 1;
            }
            s.found = h;
            0
        }
    }
    let mut s = Search {
        name: wide(name),
        found: ptr::null_mut(),
    };
    unsafe {
        EnumWindows(Some(each), &mut s as *mut _ as LPARAM);
    }
    (!s.found.is_null()).then_some(s.found)
}
/// O que outra cópia mandou. Só texto curto com a nossa assinatura.
///
/// # Safety
/// `lp` precisa ser o parâmetro de um WM_COPYDATA em andamento.
pub unsafe fn message(lp: LPARAM) -> Option<String> {
    unsafe {
        let data = (lp as *const COPYDATASTRUCT).as_ref()?;
        if data.dwData != MARK || data.cbData > 8192 {
            return None;
        }
        if data.cbData == 0 {
            return Some(String::new());
        }
        let bytes = std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize);
        std::str::from_utf8(bytes).ok().map(str::to_owned)
    }
}

// ---- Bandeja e avisos ----

thread_local! {
    static ICON: RefCell<Option<NOTIFYICONDATAW>> = const { RefCell::new(None) };
    static BORN: Cell<u32> = const { Cell::new(0) };
}
/// O Explorer avisa por esta mensagem que reiniciou e perdeu os ícones.
pub fn reborn() -> u32 {
    BORN.with(|b| {
        if b.get() == 0 {
            b.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
        }
        b.get()
    })
}
/// Liga a janela principal ao sistema.
pub fn attach(hwnd: HWND) {
    WINDOW.store(hwnd as isize, Ordering::Relaxed);
    unsafe {
        SetPropW(hwnd, wide(&badge()).as_ptr(), 1 as _);
        // O Winit registra um alvo de arrastar que ignora o que recebe. O do sistema basta aqui.
        windows_sys::Win32::System::Ole::RevokeDragDrop(hwnd);
        DragAcceptFiles(hwnd, 1);
    }
}
pub fn window() -> HWND {
    WINDOW.load(Ordering::Relaxed) as HWND
}
pub fn tray() -> bool {
    let hwnd = window();
    if hwnd.is_null() {
        return false;
    }
    let mut d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: TRAY,
        ..Default::default()
    };
    unsafe {
        d.hIcon = LoadImageW(
            GetModuleHandleW(ptr::null()),
            1usize as _,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        ) as _;
        copy(&mut d.szTip, "DESGRAÇAFLIX");
        Shell_NotifyIconW(NIM_DELETE, &d);
        if Shell_NotifyIconW(NIM_ADD, &d) == 0 {
            return false;
        }
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        Shell_NotifyIconW(NIM_SETVERSION, &d);
    }
    ICON.with(|i| i.replace(Some(d)));
    true
}
pub fn has_tray() -> bool {
    ICON.with(|i| i.borrow().is_some())
}
pub fn untray() {
    if let Some(d) = ICON.with(|i| i.take()) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &d);
        }
    }
}
/// Texto que aparece com o cursor sobre o ícone.
pub fn tip(text: &str) {
    ICON.with(|i| {
        if let Some(d) = i.borrow_mut().as_mut() {
            d.uFlags = NIF_TIP | NIF_SHOWTIP;
            copy(&mut d.szTip, text);
            unsafe {
                Shell_NotifyIconW(NIM_MODIFY, d);
            }
        }
    });
}
pub fn notify(title: &str, text: &str) -> bool {
    ICON.with(|i| {
        let mut i = i.borrow_mut();
        let Some(d) = i.as_mut() else {
            return false;
        };
        d.uFlags = NIF_INFO;
        d.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME | NIIF_NOSOUND;
        copy(&mut d.szInfoTitle, title);
        copy(&mut d.szInfo, text);
        unsafe { Shell_NotifyIconW(NIM_MODIFY, d) != 0 }
    })
}
/// Menu da bandeja. Nome vazio vira um traço. Devolve o número da opção, ou zero.
pub fn menu(items: &[(u32, String)]) -> u32 {
    let hwnd = window();
    unsafe {
        let m = CreatePopupMenu();
        for (id, name) in items {
            if name.is_empty() {
                AppendMenuW(m, MF_SEPARATOR, 0, ptr::null());
            } else {
                let style = if *id == 0 {
                    MF_STRING | MF_GRAYED
                } else {
                    MF_STRING
                };
                AppendMenuW(m, style, *id as usize, wide(name).as_ptr());
            }
        }
        SetMenuDefaultItem(m, items.first().map_or(0, |i| i.0), 0);
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        // Sem isto o menu não fecha quando se clica fora dele.
        SetForegroundWindow(hwnd);
        let picked = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            hwnd,
            ptr::null(),
        );
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(m);
        picked as u32
    }
}

// ---- Janela ----

pub fn hide() {
    unsafe {
        ShowWindow(window(), SW_HIDE);
    }
}
pub fn show() {
    let h = window();
    unsafe {
        ShowWindow(
            h,
            if IsIconic(h) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
        SetForegroundWindow(h);
        SetFocus(h);
    }
}
pub fn place(h: HWND) -> Option<Place> {
    let mut p = WINDOWPLACEMENT {
        length: size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe {
        if h.is_null() || GetWindowPlacement(h, &mut p) == 0 {
            return None;
        }
    }
    let r = p.rcNormalPosition;
    Some(Place {
        x: r.left,
        y: r.top,
        width: r.right - r.left,
        height: r.bottom - r.top,
        maximized: p.showCmd == SW_SHOWMAXIMIZED as u32
            || (p.showCmd == SW_SHOWMINIMIZED as u32 && p.flags & WPF_RESTORETOMAXIMIZED != 0),
    })
}
/// Volta ao último lugar. O próprio Windows corrige quando o monitor não existe mais.
pub fn put(h: HWND, place: Place) {
    if place.width < 200 || place.height < 120 {
        return;
    }
    unsafe {
        let p = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            showCmd: if place.maximized {
                SW_SHOWMAXIMIZED
            } else if IsWindowVisible(h) != 0 {
                SW_SHOWNORMAL
            } else {
                SW_HIDE
            } as u32,
            rcNormalPosition: RECT {
                left: place.x,
                top: place.y,
                right: place.x + place.width,
                bottom: place.y + place.height,
            },
            ..Default::default()
        };
        SetWindowPlacement(h, &p);
    }
}
/// Não deixa o computador dormir, nem a tela quando há filme.
pub fn awake(work: bool, film: bool) {
    unsafe {
        SetThreadExecutionState(
            ES_CONTINUOUS
                | if work || film { ES_SYSTEM_REQUIRED } else { 0 }
                | if film { ES_DISPLAY_REQUIRED } else { 0 },
        );
    }
}

// ---- Progresso na barra de tarefas ----

const TASKBAR: GUID = GUID::from_u128(0x56fdf344_fd6d_11d0_958a_006097c9a090);
const TASKBAR3: GUID = GUID::from_u128(0xea1afb91_9e28_4b86_90e9_9e9f8a5eefaf);
/// Só os métodos que interessam de ITaskbarList3, na posição em que o Windows os declara.
#[repr(C)]
struct Taskbar {
    _unknown: [usize; 3],
    start: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    _tabs: [usize; 5],
    value: unsafe extern "system" fn(*mut c_void, HWND, u64, u64) -> HRESULT,
    state: unsafe extern "system" fn(*mut c_void, HWND, i32) -> HRESULT,
}
thread_local! { static BAR: Cell<*mut c_void> = const { Cell::new(ptr::null_mut()) }; }
/// `None` apaga. Pausado fica amarelo.
pub fn progress(percent: Option<u32>, paused: bool) {
    BAR.with(|bar| unsafe {
        if bar.get().is_null() {
            if percent.is_none() {
                return;
            }
            let mut p = ptr::null_mut();
            // O Winit já iniciou o COM neste fio.
            if CoCreateInstance(
                &TASKBAR,
                ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &TASKBAR3,
                &mut p,
            ) < 0
            {
                return;
            }
            bar.set(p);
            ((**(p as *const *const Taskbar)).start)(p);
        }
        let p = bar.get();
        let table = &**(p as *const *const Taskbar);
        if let Some(n) = percent {
            (table.value)(p, window(), u64::from(n.max(1)), 100);
        }
        (table.state)(
            p,
            window(),
            match percent {
                None => 0,
                Some(_) if paused => 8,
                _ => 2,
            },
        );
    });
}

// ---- Registro: só por escolha da pessoa ----

const RUN: windows_sys::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
fn write(path: windows_sys::core::PCWSTR, name: Option<&str>, value: &str) -> bool {
    let value = wide(value);
    let name = name.map(wide);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            path,
            name.as_ref().map_or(ptr::null(), |n| n.as_ptr()),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        ) == 0
    }
}
fn stored(path: windows_sys::core::PCWSTR, name: Option<&str>) -> Option<String> {
    let name = name.map(wide);
    let mut buf = [0u16; 1024];
    let mut size = size_of_val(&buf) as u32;
    unsafe {
        (RegGetValueW(
            HKEY_CURRENT_USER,
            path,
            name.as_ref().map_or(ptr::null(), |n| n.as_ptr()),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        ) == 0)
            .then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
    }
}
fn exe() -> String {
    std::env::current_exe()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn start_line() -> String {
    format!("\"{}\" --bandeja", exe())
}
pub fn autostart() -> bool {
    stored(RUN, Some("DESGRACAFLIX")).is_some_and(|v| v == start_line())
}
pub fn set_autostart(on: bool) -> bool {
    if on {
        return write(RUN, Some("DESGRACAFLIX"), &start_line());
    }
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("DESGRACAFLIX")) == 0 }
}
/// Os endereços que o aplicativo sabe abrir.
const LINKS: [&str; 2] = ["magnet", "stremio"];
fn link_line() -> String {
    format!("\"{}\" \"%1\"", exe())
}
pub fn links() -> bool {
    LINKS.iter().all(|k| {
        stored(
            wide(&format!("Software\\Classes\\{k}\\shell\\open\\command")).as_ptr(),
            None,
        )
        .is_some_and(|v| v == link_line())
    })
}
pub fn set_links(on: bool) -> bool {
    LINKS.iter().all(|k| {
        let root = wide(&format!("Software\\Classes\\{k}"));
        let command = wide(&format!("Software\\Classes\\{k}\\shell\\open\\command"));
        if on {
            // Guarda quem abria antes, para devolver ao desligar.
            if let Some(old) = stored(command.as_ptr(), None)
                && old != link_line()
                && !write(root.as_ptr(), Some("AntesDoDesgracaflix"), &old)
            {
                return false;
            }
            write(root.as_ptr(), None, &format!("URL:{k}"))
                && write(root.as_ptr(), Some("URL Protocol"), "")
                && write(command.as_ptr(), None, &link_line())
        } else if stored(command.as_ptr(), None).is_none_or(|v| v != link_line()) {
            // Nunca ligado, ou outro programa assumiu depois. Não é nosso para apagar.
            true
        } else if let Some(old) = stored(root.as_ptr(), Some("AntesDoDesgracaflix")) {
            write(command.as_ptr(), None, &old)
                && unsafe {
                    RegDeleteKeyValueW(HKEY_CURRENT_USER, root.as_ptr(), w!("AntesDoDesgracaflix"))
                        == 0
                }
        } else {
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, root.as_ptr()) == 0 }
        }
    })
}

// ---- Arquivos ----

pub fn free_space(folder: &Path) -> Option<u64> {
    // A pasta pode ainda não existir. Vale o primeiro pedaço do caminho que existe.
    let folder = folder.ancestors().find(|p| p.is_dir())?;
    let mut free = 0;
    unsafe {
        (GetDiskFreeSpaceExW(
            wide(&folder.to_string_lossy()).as_ptr(),
            &mut free,
            ptr::null_mut(),
            ptr::null_mut(),
        ) != 0)
            .then_some(free)
    }
}
/// Manda para a Lixeira.
pub fn trash(file: &Path) -> bool {
    let mut from: Vec<u16> = wide(&file.to_string_lossy());
    from.push(0);
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut op) == 0 && !file.exists() }
}
/// Abre a pasta com o arquivo já escolhido.
pub fn reveal(file: &Path) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", file.display()))
        .spawn()
        .is_ok()
}
/// `filter` alterna nome e máscara. Com `name`, é a janela de salvar. Chame fora do fio da interface.
pub fn pick_file(title: &str, filter: &[&str], name: Option<&str>) -> Option<PathBuf> {
    let filter: Vec<u16> = filter.iter().flat_map(|s| wide(s)).chain([0]).collect();
    let title = wide(title);
    let mut buf = [0u16; 2048];
    if let Some(name) = name {
        copy(&mut buf, name);
    }
    let ext = wide("json");
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: window(),
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        lpstrTitle: title.as_ptr(),
        Flags: OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
        ..Default::default()
    };
    let ok = unsafe {
        if name.is_some() {
            o.Flags |= OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;
            o.lpstrDefExt = ext.as_ptr();
            GetSaveFileNameW(&mut o)
        } else {
            o.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut o)
        }
    } != 0;
    let end = buf.iter().position(|c| *c == 0).unwrap_or(0);
    ok.then(|| String::from_utf16_lossy(&buf[..end]).into())
}
/// Chame fora do fio da interface.
pub fn pick_folder(title: &str) -> Option<PathBuf> {
    let title = wide(title);
    let mut buf = [0u16; 1024];
    unsafe {
        CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let info = BROWSEINFOW {
            hwndOwner: window(),
            lpszTitle: title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
            ..Default::default()
        };
        let list = SHBrowseForFolderW(&info);
        let ok = !list.is_null() && SHGetPathFromIDListW(list, buf.as_mut_ptr()) != 0;
        CoTaskMemFree(list as _);
        CoUninitialize();
        let end = buf.iter().position(|c| *c == 0).unwrap_or(0);
        ok.then(|| String::from_utf16_lossy(&buf[..end]).into())
    }
}
/// Os arquivos soltos sobre a janela.
pub fn dropped(drop: HDROP) -> Vec<String> {
    let mut out = vec![];
    unsafe {
        for i in 0..DragQueryFileW(drop, u32::MAX, ptr::null_mut(), 0).min(20) {
            let mut buf = [0u16; 2048];
            let n = DragQueryFileW(drop, i, buf.as_mut_ptr(), buf.len() as u32);
            out.push(String::from_utf16_lossy(&buf[..n as usize]));
        }
        DragFinish(drop);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notices_keep_whole_characters() {
        let mut b = [1u16; 5];
        copy(&mut b, "ab🎬🎬");
        assert_eq!(String::from_utf16(&b[..4]).unwrap(), "ab🎬");
        assert_eq!(b[4], 0);
        copy(&mut b, "");
        assert_eq!(b, [0; 5]);
    }
    #[test]
    fn disk_space_of_a_folder_that_does_not_exist_yet() {
        let p = std::env::temp_dir().join("desgracaflix/nao/existe");
        assert!(free_space(&p).unwrap() > 0);
    }
    #[test]
    fn foreign_messages_are_ignored() {
        let text = b"magnet:?xt=1";
        let mut d = COPYDATASTRUCT {
            dwData: MARK,
            cbData: text.len() as u32,
            lpData: text.as_ptr() as *mut _,
        };
        unsafe {
            assert_eq!(message(&d as *const _ as _).unwrap(), "magnet:?xt=1");
            d.dwData = 1;
            assert!(message(&d as *const _ as _).is_none());
        }
    }
}
