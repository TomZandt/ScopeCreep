//! The app on Windows.
use std::ffi::OsStr;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use winit::window::WindowAttributes;

/// A child started from the app must not open a console window (the app has none: `windows_subsystem`).
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// What the primary shortcut modifier is called in a menu.
pub const PRIMARY_MODIFIER: &str = "Ctrl";

/// Whether the primary modifier is the Command key (a Mac) rather than Control.
pub const PRIMARY_IS_CMD: bool = false;

/// The system menu bar's app menu: none here, the app's menu bar is in its Window.
pub struct AppMenu;

/// Put the app menu in the system menu bar (a Mac has one): nothing to do here.
pub fn install_app_menu() -> Option<AppMenu> {
    None
}

/// The folder the app remembers its settings in: `%APPDATA%\ScopeCreep`. None without `APPDATA`.
pub fn settings_folder() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(base).join("ScopeCreep"))
}

/// The Python to run the Resolve helper under: the first that exists of [`python_candidates`]. With none, the
/// first candidate, so the Colour Setup line names where Resolve's own would be.
///
/// Resolve on Windows documents its scripting for a Python the user installs; the helper itself finds the
/// scripting module (`%PROGRAMDATA%\Blackmagic Design\DaVinci Resolve\Support\Developer\Scripting\Modules`) and
/// `fusionscript.dll` (in Resolve's install folder) when that Python cannot import it by itself.
pub fn resolve_python() -> PathBuf {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    let candidates = python_candidates(
        var("ProgramFiles").as_deref(),
        var("SystemRoot").as_deref(),
        var("LOCALAPPDATA").as_deref(),
        var("PATH").as_deref(),
    );
    // `symlink_metadata`, not `exists`: the Python launcher and Store installs are app execution aliases,
    // reparse points that `exists` may not follow.
    candidates
        .iter()
        .find(|p| std::fs::symlink_metadata(p).is_ok())
        .or(candidates.first())
        .cloned()
        .unwrap_or_else(|| PathBuf::from("python.exe"))
}

/// Where a Python able to run the helper may be, best first: the Python Resolve bundles in its install folder's
/// `ResolvePython` subfolder (Python 3.14 with Resolve 21; it imports the scripting module by itself), the Python launcher `py.exe` (installed with python.org's
/// Python, it runs the newest Python 3 and passes the arguments on), then `python.exe` on `PATH`. The
/// `WindowsApps` folder goes last: its `python.exe` may be Windows' stand-in that only offers the Store.
/// Resolve's install paths are listed in `scripting_paths` of harness/scopecreep_harness/resolve_api.py; keep the
/// bundled Python here the same.
fn python_candidates(
    program_files: Option<&OsStr>,
    system_root: Option<&OsStr>,
    local_app_data: Option<&OsStr>,
    path: Option<&OsStr>,
) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let program_files =
        program_files.map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
    found.push(
        program_files.join(r"Blackmagic Design\DaVinci Resolve\ResolvePython\ResolvePython.exe"),
    );
    found.push(
        system_root
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
            .join("py.exe"),
    );
    if let Some(local) = local_app_data {
        found.push(PathBuf::from(local).join(r"Programs\Python\Launcher\py.exe"));
    }
    let (store, plain): (Vec<PathBuf>, Vec<PathBuf>) = path
        .map(|p| {
            std::env::split_paths(p)
                .filter(|d| !d.as_os_str().is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter()
        .partition(|d| d.ends_with("WindowsApps"));
    found.extend(plain.iter().map(|d| d.join("python.exe")));
    found.extend(store.iter().map(|d| d.join("py.exe")));
    found.extend(store.iter().map(|d| d.join("python.exe")));
    found
}

/// The job object every Resolve helper is put in. The app holds its only handle, never inheritable, and never
/// closes it, so Windows closes it when the app's process ends however it ends, and kill-on-close then ends
/// every helper in it: the job object is Windows' parent-death signal. Made on first use; a failure is not
/// kept, so the next helper tries again.
fn helper_job() -> io::Result<HANDLE> {
    // A HANDLE is a pointer, which a static cannot hold; it is kept as its address.
    static JOB: Mutex<Option<usize>> = Mutex::new(None);
    let mut job = JOB.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(address) = *job {
        return Ok(address as HANDLE);
    }
    // SAFETY: no security attributes (so the handle is not inheritable) and no name; the information block is a
    // valid JOBOBJECT_EXTENDED_LIMIT_INFORMATION of the size given; a job that cannot be set up is closed once.
    unsafe {
        let made = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if made.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            made,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok == 0 {
            let e = io::Error::last_os_error();
            CloseHandle(made);
            return Err(e);
        }
        *job = Some(made as usize);
        Ok(made)
    }
}

/// Start the Resolve helper's process so it dies with the app, even when the app is killed or crashes: it goes
/// into the app's kill-on-close job object ([`helper_job`]). No console window. It holds nothing the app
/// opened, since Windows passes a child only the handles marked inheritable and the standard library marks only
/// its pipes. A helper that cannot be put in the job is killed at once, and the error returned.
///
/// The helper is put in the job just after it starts; an app killed in those microseconds would leave it
/// running until it next reads its closed stdin. The helper starts no processes of its own in that time.
pub fn spawn_tied_to_app(command: &mut Command) -> io::Result<Child> {
    command.creation_flags(CREATE_NO_WINDOW);
    let job = helper_job().map_err(|e| {
        io::Error::new(e.kind(), format!("no job object to tie it to the app: {e}"))
    })?;
    let mut child = command.spawn()?;
    // SAFETY: both handles are open: the job is never closed, the child's handle is owned by `child`.
    if unsafe { AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) } == 0 {
        let e = io::Error::last_os_error();
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::new(
            e.kind(),
            format!("it could not be tied to the app: {e}"),
        ));
    }
    Ok(child)
}

/// Start the system's opener on `url` (the default browser for a web link). `rundll32` takes the URL as it is,
/// where `cmd /C start` would split it at every `&`.
pub fn open_url(url: &str) -> std::io::Result<Child> {
    Command::new("rundll32")
        .arg("url.dll,FileProtocolHandler")
        .arg(url)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
}

/// Open a downloaded Installer so that Windows asks for the administrator rights it needs (UAC). A plain process
/// start of an exe that requires elevation fails (ERROR_ELEVATION_REQUIRED), so this is ShellExecute's "open"
/// verb, which honours the exe's manifest. Returns once Windows has taken the request (or refused it); it does
/// not wait for the Installer.
pub fn open_installer(path: &std::path::Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &OsStr| s.encode_wide().chain(Some(0)).collect::<Vec<u16>>();
    let verb = wide(OsStr::new("open"));
    let file = wide(path.as_os_str());
    // SAFETY: both strings are NUL-terminated and outlive the call; the other arguments are null.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute answers a value above 32 on success, an error code up to 32 otherwise.
    if (result as usize) > 32 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Windows would not open the Installer (code {})",
            result as usize
        )))
    }
}

/// The window's platform attributes: the title-bar icon (the exe carries the same one for the taskbar and Start
/// menu, `app/build.rs`). winit makes the app per-monitor DPI aware, so the Window's scale factor follows the
/// display it is on.
pub fn window_attributes(attributes: WindowAttributes) -> WindowAttributes {
    attributes.with_window_icon(super::window_icon())
}

/// The graphics backend: Vulkan, which NVIDIA's Windows driver always ships (ScopeCreep needs an NVIDIA GPU).
/// On DirectX 12 every atomic the scopes use becomes a full interlocked operation, and a UHD frame took 28.5 ms of
/// GPU against 4.6 ms on Vulkan on the same card, too slow for UHD 50 (ADR 0056). `WGPU_BACKEND` still overrides
/// it, for trying another.
pub fn graphics(mut descriptor: wgpu::InstanceDescriptor) -> wgpu::InstanceDescriptor {
    descriptor.backends = wgpu::Backends::VULKAN;
    descriptor
}

/// The operating system's family, as the Report's OS row says it.
pub const OS_NAME: &str = "Windows";

/// The Windows version, from the `ver` command, or "unknown".
pub fn os_version() -> String {
    Command::new("cmd")
        .args(["/C", "ver"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// The processor's name as the maker sells it ("AMD Ryzen 9 5950X 16-Core Processor") and its thread count, from the
/// registry. Falls back to the environment's family/model/stepping line, which names no product, then to "unknown".
pub fn cpu_name() -> String {
    let named = Command::new("reg")
        .args([
            "query",
            r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "/v",
            "ProcessorNameString",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .and_then(|o| processor_name_from_reg(&String::from_utf8_lossy(&o.stdout)));
    let name = named.unwrap_or_else(|| {
        std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "unknown".to_string())
    });
    match std::env::var("NUMBER_OF_PROCESSORS") {
        Ok(threads) if !threads.trim().is_empty() => format!("{name}, {} threads", threads.trim()),
        _ => name,
    }
}

/// The value of `ProcessorNameString` in the output of `reg query`, or None.
fn processor_name_from_reg(output: &str) -> Option<String> {
    output
        .lines()
        .find(|l| l.trim_start().starts_with("ProcessorNameString"))
        .and_then(|l| l.split_once("REG_SZ"))
        .map(|(_, v)| v.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|v| !v.is_empty())
}

/// Put `text` on the clipboard with PowerShell's `Set-Clipboard`, reading it as UTF-8.
pub fn copy_to_clipboard(text: &str) -> std::io::Result<()> {
    let mut command = Command::new("powershell");
    command
        .args([
            "-NoProfile",
            "-Command",
            "[Console]::InputEncoding = [Text.Encoding]::UTF8; [Console]::In.ReadToEnd() | Set-Clipboard",
        ])
        .creation_flags(CREATE_NO_WINDOW);
    super::feed_text(command, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn the_processor_name_is_read_from_reg_query_output() {
        let out = "\r\nHKEY_LOCAL_MACHINE\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\r\n    ProcessorNameString    REG_SZ    AMD Ryzen 9 5950X 16-Core Processor            \r\n\r\n";
        assert_eq!(
            super::processor_name_from_reg(out).as_deref(),
            Some("AMD Ryzen 9 5950X 16-Core Processor")
        );
        assert_eq!(super::processor_name_from_reg("ERROR: not found"), None);
    }

    fn candidates(path: &str) -> Vec<PathBuf> {
        python_candidates(
            Some(OsStr::new(r"D:\Apps")),
            Some(OsStr::new(r"C:\WINDOWS")),
            Some(OsStr::new(r"C:\Users\c\AppData\Local")),
            Some(&OsString::from(path)),
        )
    }

    #[test]
    fn resolve_bundled_python_comes_first_then_the_launcher() {
        let c = candidates("");
        assert_eq!(
            c,
            [
                PathBuf::from(
                    r"D:\Apps\Blackmagic Design\DaVinci Resolve\ResolvePython\ResolvePython.exe"
                ),
                PathBuf::from(r"C:\WINDOWS\py.exe"),
                PathBuf::from(r"C:\Users\c\AppData\Local\Programs\Python\Launcher\py.exe"),
            ]
        );
    }

    #[test]
    fn python_on_path_comes_before_the_windows_apps_stand_in() {
        let c =
            candidates(r"C:\Users\c\AppData\Local\Microsoft\WindowsApps;C:\Python313;;C:\Tools");
        assert_eq!(
            &c[3..],
            [
                PathBuf::from(r"C:\Python313\python.exe"),
                PathBuf::from(r"C:\Tools\python.exe"),
                PathBuf::from(r"C:\Users\c\AppData\Local\Microsoft\WindowsApps\py.exe"),
                PathBuf::from(r"C:\Users\c\AppData\Local\Microsoft\WindowsApps\python.exe"),
            ]
        );
    }
}
