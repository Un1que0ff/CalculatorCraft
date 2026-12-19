// CalculatorCraftSetup.exe: installs CalculatorCraft for the current Windows user.
//
//   CalculatorCraftSetup.exe                 install (choose the folder and a desktop shortcut),
//                                            or update / uninstall when it is installed
//   CalculatorCraftSetup.exe /S              install or update silently
//                            /D=<folder>     ...into this folder
//                            /restart        ...and start CalculatorCraft afterwards
//                                            (the app's "Update now" uses /S /restart)
//   CalculatorCraftSetup.exe --uninstall     remove it (Settings → Apps runs this: the
//                                            setup copies itself next to the app as uninstall.exe)
//   add /S to --uninstall for a silent removal that keeps the user's data
//
// Installs to %LOCALAPPDATA%\Programs\CalculatorCraft by default: no administrator
// rights needed. Adds a Start menu shortcut, an optional desktop shortcut and an
// entry in Settings → Apps, and leaves installed.txt next to the exe so the app knows
// it can update itself with this setup.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../src/icon_art.rs"]
mod icon_art;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, Stroke, TextStyle, Ui, vec2};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SHGetKnownFolderPath, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE};
use windows::core::{BOOL, HSTRING, Interface, PWSTR};

include!(concat!(env!("OUT_DIR"), "/payload.rs"));

const VERSION: &str = env!("CALCULATORCRAFT_VERSION");
const APP: &str = "CalculatorCraft";
const EXE: &str = "CalculatorCraft.exe";
const UNINSTALLER: &str = "uninstall.exe";
const MARKER: &str = "installed.txt";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CalculatorCraft";
const REPO_URL: &str = "https://github.com/Un1que0ff/CalculatorCraft";

// ---------------------------------------------------------------- places

fn env_path(var: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default())
}

/// Where a new install goes unless another folder is chosen.
fn default_dir() -> PathBuf {
    env_path("LOCALAPPDATA").join("Programs").join(APP)
}

/// The user's settings, history, saved numbers and backups.
fn data_dir() -> PathBuf {
    env_path("LOCALAPPDATA").join(APP)
}

/// Folder of the installed CalculatorCraft (from Settings → Apps), if it is there.
fn installed_dir() -> Option<PathBuf> {
    let reg = reg_get(HKEY_CURRENT_USER, UNINSTALL_KEY, "InstallLocation").map(PathBuf::from);
    reg.into_iter().chain(Some(default_dir())).find(|d| d.join(EXE).exists())
}

fn installed_version() -> Option<String> {
    installed_dir()?;
    reg_get(HKEY_CURRENT_USER, UNINSTALL_KEY, "DisplayVersion")
}

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

fn start_menu_shortcut() -> Option<PathBuf> {
    known_folder(&FOLDERID_Programs).map(|d| d.join(format!("{APP}.lnk")))
}

fn desktop_shortcut() -> Option<PathBuf> {
    known_folder(&FOLDERID_Desktop).map(|d| d.join(format!("{APP}.lnk")))
}

fn has_desktop_shortcut() -> bool {
    desktop_shortcut().is_some_and(|p| p.exists())
}

/// A folder picked with "Change…" gets its own CalculatorCraft subfolder.
fn folder_for(picked: &Path) -> PathBuf {
    if picked.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(APP)) { picked.to_path_buf() } else { picked.join(APP) }
}

// ---------------------------------------------------------------- registry

fn reg_get(root: HKEY, path: &str, name: &str) -> Option<String> {
    unsafe {
        let mut buf = [0u16; 2048];
        let mut size = (buf.len() * 2) as u32;
        RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)).ok().ok()?;
        let n = (size as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buf[..n])).filter(|s| !s.is_empty())
    }
}

fn reg_get_dword(root: HKEY, path: &str, name: &str) -> Option<u32> {
    unsafe {
        let mut v = 0u32;
        let mut size = 4u32;
        RegGetValueW(root, &HSTRING::from(path), &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)).ok().ok()?;
        Some(v)
    }
}

/// The Windows taskbar is light: the window icon is then black (like CalculatorCraft's).
fn taskbar_light() -> bool {
    reg_get_dword(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme").is_some_and(|v| v != 0)
}

fn reg_set(root: HKEY, path: &str, name: &str, value: &str) {
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyW(root, &HSTRING::from(path), &mut key).is_ok() {
            let data: Vec<u8> = value.encode_utf16().chain(Some(0)).flat_map(|c| c.to_le_bytes()).collect();
            let _ = RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(&data));
            let _ = RegCloseKey(key);
        }
    }
}

fn reg_set_dword(root: HKEY, path: &str, name: &str, value: u32) {
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyW(root, &HSTRING::from(path), &mut key).is_ok() {
            let _ = RegSetValueExW(key, &HSTRING::from(name), None, REG_DWORD, Some(&value.to_le_bytes()));
            let _ = RegCloseKey(key);
        }
    }
}

// ---------------------------------------------------------------- the running app

fn window_exe(h: HWND) -> Option<PathBuf> {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(proc, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(proc);
        ok.then(|| PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])))
    }
}

/// Visible windows of the CalculatorCraft in `dir` (not other copies, such as a portable one).
fn app_windows(dir: &Path) -> Vec<HWND> {
    struct Find {
        exe: String,
        found: Vec<HWND>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        let f = unsafe { &mut *(l.0 as *mut Find) };
        if unsafe { IsWindowVisible(h) }.as_bool() && window_exe(h).is_some_and(|p| p.to_string_lossy().to_lowercase() == f.exe) {
            f.found.push(h);
        }
        BOOL(1)
    }
    let mut f = Find { exe: dir.join(EXE).to_string_lossy().to_lowercase(), found: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut Find as isize));
    }
    f.found
}

/// Asks the installed CalculatorCraft to close (it saves everything first) and waits.
fn close_app(dir: &Path) -> bool {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut asked = false;
    loop {
        let open = app_windows(dir);
        if open.is_empty() {
            if asked {
                std::thread::sleep(Duration::from_millis(600));
            }
            return true;
        }
        if !asked {
            for h in open {
                unsafe {
                    let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            asked = true;
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// Writes a file, retrying for a few seconds while the old exe is still letting go.
fn write_retry(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    let mut last = String::new();
    for _ in 0..40 {
        match std::fs::write(path, bytes) {
            Ok(()) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Err(format!("Could not write {}: {last}", path.display()))
}

fn make_shortcut(lnk: &Path, target: &Path, workdir: &Path) -> windows::core::Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(workdir.as_os_str()))?;
        link.SetDescription(&HSTRING::from("Calculator: scientific, quick answers, medical, units, sizes, currency"))?;
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true)
    }
}

/// Windows caches icons: this makes shortcuts show the new one after an update.
fn refresh_icons() {
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

fn start_app(dir: &Path) {
    let _ = std::process::Command::new(dir.join(EXE)).current_dir(dir).spawn();
}

// ---------------------------------------------------------------- install / uninstall

fn install(dir: &Path, desktop: bool) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // for the shortcuts
    }
    let exe = dir.join(EXE);
    if exe.exists() && !close_app(dir) {
        return Err("CalculatorCraft is still open. Close it and try again.".into());
    }
    write_retry(&exe, APP_EXE)?;
    write_retry(&dir.join(MARKER), format!("Installed by CalculatorCraftSetup {VERSION}\r\nDelete this file and the app opens the download page instead of updating itself.\r\n").as_bytes())?;

    // A copy of this setup, for "Uninstall" in Settings → Apps.
    let uninstaller = dir.join(UNINSTALLER);
    if let Ok(me) = std::env::current_exe() {
        if me.canonicalize().ok() != uninstaller.canonicalize().ok() {
            let _ = std::fs::copy(&me, &uninstaller);
        }
    }

    for lnk in start_menu_shortcut().into_iter().chain(desktop.then(desktop_shortcut).flatten()) {
        if let Some(p) = lnk.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        make_shortcut(&lnk, &exe, dir).map_err(|e| format!("Could not make the shortcut {}: {e}", lnk.display()))?;
    }
    if !desktop {
        if let Some(d) = desktop_shortcut() {
            let _ = std::fs::remove_file(d);
        }
    }

    // Settings → Apps.
    let k = UNINSTALL_KEY;
    let h = HKEY_CURRENT_USER;
    reg_set(h, k, "DisplayName", APP);
    reg_set(h, k, "DisplayVersion", VERSION);
    reg_set(h, k, "Publisher", "Un1que0ff");
    reg_set(h, k, "DisplayIcon", &format!("{},0", exe.display()));
    reg_set(h, k, "InstallLocation", &dir.display().to_string());
    reg_set(h, k, "UninstallString", &format!("\"{}\" --uninstall", uninstaller.display()));
    reg_set(h, k, "QuietUninstallString", &format!("\"{}\" --uninstall /S", uninstaller.display()));
    reg_set(h, k, "URLInfoAbout", REPO_URL);
    reg_set(h, k, "HelpLink", &format!("{REPO_URL}/issues"));
    reg_set_dword(h, k, "EstimatedSize", (APP_EXE.len() / 1024) as u32 + 1);
    reg_set_dword(h, k, "NoModify", 1);
    reg_set_dword(h, k, "NoRepair", 1);
    refresh_icons();
    Ok(())
}

fn uninstall(dir: &Path, delete_data: bool) -> Result<(), String> {
    if !close_app(dir) {
        return Err("CalculatorCraft is still open. Close it and try again.".into());
    }
    for lnk in start_menu_shortcut().into_iter().chain(desktop_shortcut()) {
        // Only our own shortcuts (they point at the installed exe).
        if lnk.exists() {
            let _ = std::fs::remove_file(lnk);
        }
    }
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(UNINSTALL_KEY));
    }
    // Only CalculatorCraft's own files, never anything else in the folder.
    let exe = dir.join(EXE);
    for _ in 0..20 {
        if !exe.exists() || std::fs::remove_file(&exe).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    if exe.exists() {
        return Err(format!("Could not remove {}", exe.display()));
    }
    let _ = std::fs::remove_file(dir.join(MARKER));
    if delete_data {
        let _ = std::fs::remove_dir_all(data_dir());
    }
    refresh_icons();
    Ok(())
}

/// The uninstaller can't delete itself while it runs: a hidden command does it
/// (and removes the folder if it is empty) a moment after this process exits.
fn delete_self_later(dir: &Path) {
    use std::os::windows::process::CommandExt;
    let me = dir.join(UNINSTALLER);
    let running_from_dir = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok()) == me.canonicalize().ok();
    if running_from_dir {
        let _ = std::process::Command::new("cmd")
            .raw_arg(format!("/c ping 127.0.0.1 -n 3 >nul & del /f /q \"{}\" & rmdir \"{}\"", me.display(), dir.display()))
            .creation_flags(0x0800_0000) // no console window
            .spawn();
    } else {
        let _ = std::fs::remove_file(&me);
        let _ = std::fs::remove_dir(dir);
    }
}

// ---------------------------------------------------------------- command line

struct Args {
    silent: bool,
    restart: bool,
    uninstall: bool,
    dir: Option<PathBuf>,
}

fn args() -> Args {
    let mut a = Args { silent: false, restart: false, uninstall: false, dir: None };
    for arg in std::env::args().skip(1) {
        let low = arg.to_lowercase();
        match low.as_str() {
            "/s" | "-s" | "--silent" | "/silent" => a.silent = true,
            "/restart" | "--restart" => a.restart = true,
            "--uninstall" | "/uninstall" | "-u" => a.uninstall = true,
            _ if low.starts_with("/d=") => a.dir = Some(PathBuf::from(arg[3..].trim_matches('"'))),
            _ => {}
        }
    }
    a
}

fn main() {
    let a = args();
    if a.silent {
        let code = if a.uninstall {
            let dir = a.dir.or_else(installed_dir).unwrap_or_else(default_dir);
            let r = uninstall(&dir, false);
            if r.is_ok() {
                delete_self_later(&dir);
            }
            r
        } else {
            let dir = a.dir.or_else(installed_dir).unwrap_or_else(default_dir);
            let desktop = has_desktop_shortcut() || installed_dir().is_none();
            let r = install(&dir, desktop);
            if r.is_ok() && a.restart {
                start_app(&dir);
            }
            r
        };
        std::process::exit(if code.is_ok() { 0 } else { 1 });
    }

    let icon = egui::IconData { rgba: icon_art::rgba(64, taskbar_light()), width: 64, height: 64 };
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("{APP} Setup"))
        .with_app_id("CalculatorCraftSetup")
        .with_inner_size([540.0, 400.0])
        .with_min_inner_size([460.0, 360.0])
        .with_icon(icon);
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    let _ = eframe::run_native(&format!("{APP} Setup"), options, Box::new(move |cc| Ok(Box::new(Setup::new(cc, a.uninstall, a.dir)))));
}

// ---------------------------------------------------------------- window

const BG: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
const PANEL: Color32 = Color32::from_rgb(0x1f, 0x1f, 0x1f);
const FIELD: Color32 = Color32::from_rgb(0x27, 0x27, 0x27);
const BUTTON: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2e);
const HOVER: Color32 = Color32::from_rgb(0x3b, 0x3b, 0x3b);
const TEXT: Color32 = Color32::from_rgb(0xec, 0xec, 0xec);
const DIM: Color32 = Color32::from_rgb(0x8e, 0x8e, 0x8e);
const LINES: Color32 = Color32::from_rgb(0x38, 0x38, 0x38);
const ACCENT: Color32 = Color32::from_rgb(0x22, 0xb8, 0xcf);
const ON_ACCENT: Color32 = Color32::from_rgb(0x08, 0x1c, 0x20);
const RED: Color32 = Color32::from_rgb(0xe5, 0x48, 0x4d);

#[derive(PartialEq)]
enum Mode {
    Install,
    Uninstall,
}

enum Screen {
    Ask,
    Working,
    Done,
    Failed(String),
}

struct Setup {
    mode: Mode,
    screen: Screen,
    dir: String,
    desktop: bool,
    delete_data: bool,
    installed: Option<String>,
    rx: Option<Receiver<Result<(), String>>>,
    logo: egui::TextureHandle,
    /// Uninstall finished: delete the uninstaller when the window closes.
    cleanup: Option<PathBuf>,
}

impl Setup {
    fn new(cc: &eframe::CreationContext, uninstall: bool, dir: Option<PathBuf>) -> Self {
        style(&cc.egui_ctx);
        let logo = cc.egui_ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([128, 128], &icon_art::rgba(128, false)), egui::TextureOptions::LINEAR);
        let installed = installed_version();
        let dir = dir.or_else(installed_dir).unwrap_or_else(default_dir);
        Setup {
            mode: if uninstall { Mode::Uninstall } else { Mode::Install },
            screen: Screen::Ask,
            dir: dir.display().to_string(),
            desktop: installed.is_none() || has_desktop_shortcut(),
            delete_data: false,
            installed,
            rx: None,
            logo,
            cleanup: None,
        }
    }

    fn dir(&self) -> PathBuf {
        PathBuf::from(self.dir.trim())
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let dir = self.dir();
        let ctx = ctx.clone();
        let (install_it, desktop, delete_data) = (self.mode == Mode::Install, self.desktop, self.delete_data);
        std::thread::spawn(move || {
            let r = if install_it { install(&dir, desktop) } else { uninstall(&dir, delete_data) };
            let _ = tx.send(r);
            ctx.request_repaint();
        });
        self.rx = Some(rx);
        self.screen = Screen::Working;
    }

    fn header(&self, ui: &mut Ui, title: &str, sub: &str) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(52.0, 52.0)));
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                ui.label(RichText::new(title).size(22.0).color(TEXT));
                ui.label(RichText::new(sub).color(DIM));
            });
        });
        ui.add_space(14.0);
    }

    fn ask_install(&mut self, ui: &mut Ui) {
        let updating = self.installed.is_some();
        self.header(ui, APP, &format!("Version {VERSION} · open source calculator"));
        if let Some(v) = &self.installed {
            let text = if v == VERSION {
                format!("CalculatorCraft {v} is already installed. Install again to repair it.")
            } else {
                format!("CalculatorCraft {v} is installed. This updates it to {VERSION}; your settings, history and saved numbers stay.")
            };
            note(ui, &text);
            ui.add_space(10.0);
        }
        ui.label(RichText::new("Install folder").color(DIM));
        ui.horizontal(|ui| {
            let w = ui.available_width() - 96.0;
            ui.add_enabled(!updating, egui::TextEdit::singleline(&mut self.dir).desired_width(w));
            if ui.add_enabled(!updating, egui::Button::new("Change…").min_size(vec2(88.0, 30.0))).clicked() {
                if let Some(p) = rfd::FileDialog::new().set_title("Install CalculatorCraft in").set_directory(self.dir().parent().unwrap_or(Path::new("C:\\"))).pick_folder() {
                    self.dir = folder_for(&p).display().to_string();
                }
            }
        });
        ui.add_space(8.0);
        ui.checkbox(&mut self.desktop, "Desktop shortcut");
        ui.add_space(6.0);
        ui.label(RichText::new("For your Windows user only, no administrator rights needed. Adds a Start menu shortcut and an entry in Settings → Apps.").small().color(DIM));

        bottom(ui, |ui| {
            let label = if updating { "Update" } else { "Install" };
            if primary(ui, label, ACCENT).clicked() && !self.dir.trim().is_empty() {
                self.start(ui.ctx());
            }
            if ui.add(egui::Button::new("Cancel").min_size(vec2(96.0, 34.0))).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if updating {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if ui.add(egui::Button::new(RichText::new("Uninstall instead").color(DIM)).frame(false)).clicked() {
                        self.mode = Mode::Uninstall;
                    }
                });
            }
        });
    }

    fn ask_uninstall(&mut self, ui: &mut Ui) {
        self.header(ui, "Remove CalculatorCraft?", &format!("From {}", self.dir));
        ui.label(RichText::new("The app and its shortcuts are removed. Nothing else in the folder is touched.").color(TEXT));
        ui.add_space(12.0);
        ui.checkbox(&mut self.delete_data, "Also delete my settings, history, saved numbers and backups");
        ui.label(RichText::new(format!("They are in {}. Keep them if you may install CalculatorCraft again.", data_dir().display())).small().color(DIM));
        bottom(ui, |ui| {
            if primary(ui, "Remove", RED).clicked() {
                self.start(ui.ctx());
            }
            if ui.add(egui::Button::new("Cancel").min_size(vec2(96.0, 34.0))).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }

    fn working(&mut self, ui: &mut Ui) {
        let (title, sub) = match (&self.mode, self.installed.is_some()) {
            (Mode::Uninstall, _) => ("Removing CalculatorCraft", "Closing it and removing its files…"),
            (Mode::Install, true) => ("Updating CalculatorCraft", "Closing it and replacing its files…"),
            (Mode::Install, false) => ("Installing CalculatorCraft", "Copying files and adding shortcuts…"),
        };
        self.header(ui, title, sub);
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            ui.add(egui::Spinner::new().size(36.0).color(ACCENT));
        });
    }

    fn done(&mut self, ui: &mut Ui) {
        match self.mode {
            Mode::Install => {
                let title = if self.installed.is_some() { format!("Updated to {VERSION}") } else { format!("CalculatorCraft {VERSION} is installed") };
                let sub = if self.desktop { "Find it in the Start menu and on your desktop." } else { "Find it in the Start menu." };
                self.header(ui, &title, sub);
                note(ui, "Rates for currency and crypto are kept offline: press Update rates in the Currency tab once to download them.");
                bottom(ui, |ui| {
                    if primary(ui, "Start CalculatorCraft", ACCENT).clicked() {
                        start_app(&self.dir());
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.add(egui::Button::new("Close").min_size(vec2(96.0, 34.0))).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
            Mode::Uninstall => {
                let sub = if self.delete_data { "Your settings and history were deleted too." } else { "Your settings and history are kept for next time." };
                self.header(ui, "CalculatorCraft is removed", sub);
                bottom(ui, |ui| {
                    if primary(ui, "Close", ACCENT).clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
        }
    }

    fn failed(&mut self, ui: &mut Ui, err: String) {
        let title = if self.mode == Mode::Install { "Could not install" } else { "Could not remove" };
        self.header(ui, title, "Nothing was left half done that a retry can't fix.");
        Frame::new().fill(FIELD).corner_radius(8).inner_margin(Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(err).color(TEXT));
        });
        bottom(ui, |ui| {
            if primary(ui, "Try again", ACCENT).clicked() {
                self.start(ui.ctx());
            }
            if ui.add(egui::Button::new("Close").min_size(vec2(96.0, 34.0))).clicked() {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    }
}

impl eframe::App for Setup {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(rx) = &self.rx {
            if let Ok(r) = rx.try_recv() {
                self.rx = None;
                self.screen = match r {
                    Ok(()) => {
                        if self.mode == Mode::Uninstall {
                            self.cleanup = Some(self.dir());
                        }
                        Screen::Done
                    }
                    Err(e) => Screen::Failed(e),
                };
            }
        }
        // Closing the window in the middle of the work would leave it half done.
        if self.rx.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        egui::CentralPanel::no_frame().frame(Frame::new().fill(BG).inner_margin(Margin::same(22))).show(ui, |ui| {
            let screen = std::mem::replace(&mut self.screen, Screen::Ask);
            match screen {
                Screen::Ask => {
                    if self.mode == Mode::Install {
                        self.ask_install(ui)
                    } else {
                        self.ask_uninstall(ui)
                    }
                }
                Screen::Working => self.working(ui),
                Screen::Done => self.done(ui),
                Screen::Failed(e) => {
                    self.failed(ui, e.clone());
                    // A click on "Try again" moved on to Working; otherwise stay.
                    if matches!(self.screen, Screen::Ask) {
                        self.screen = Screen::Failed(e);
                    }
                    return;
                }
            }
            if matches!(self.screen, Screen::Ask) && !matches!(screen, Screen::Ask) {
                self.screen = screen;
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(dir) = self.cleanup.take() {
            delete_self_later(&dir);
        }
    }
}

/// Buttons at the bottom right, right to left.
fn bottom(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let h = ui.available_height();
    ui.add_space((h - 40.0).max(8.0));
    ui.separator();
    ui.with_layout(Layout::right_to_left(Align::Center), add);
}

fn primary(ui: &mut Ui, text: &str, fill: Color32) -> egui::Response {
    let ink = if fill == RED { Color32::WHITE } else { ON_ACCENT };
    ui.add(egui::Button::new(RichText::new(text).color(ink).strong()).fill(fill).min_size(vec2(120.0, 34.0)))
}

fn note(ui: &mut Ui, text: &str) {
    Frame::new().fill(PANEL).stroke(Stroke::new(1.0, LINES)).corner_radius(10).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(text).color(TEXT));
    });
}

fn style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.global_style_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Body, FontId::proportional(14.5)),
            (TextStyle::Button, FontId::proportional(14.5)),
            (TextStyle::Heading, FontId::proportional(22.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = PANEL;
        v.extreme_bg_color = FIELD;
        v.override_text_color = None;
        v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.hyperlink_color = ACCENT;
        let r = CornerRadius::same(8);
        for (w, fill) in [(&mut v.widgets.inactive, BUTTON), (&mut v.widgets.hovered, HOVER), (&mut v.widgets.active, HOVER), (&mut v.widgets.open, HOVER)] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.corner_radius = r;
            w.fg_stroke = Stroke::new(1.0, TEXT);
            w.bg_stroke = Stroke::NONE;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINES);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        v.widgets.noninteractive.corner_radius = r;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, LINES);
    });
}
