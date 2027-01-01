//! What the setup does on the computer: copy files, shortcuts, the "Apps & Features" entry,
//! and the reverse for uninstalling.

use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf, Prefix};
use windows::core::{Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Storage::FileSystem::{
    MoveFileExW, MoveFileW, FILE_ATTRIBUTE_REPARSE_POINT, MOVEFILE_DELAY_UNTIL_REBOOT,
};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

pub const APP_NAME: &str = "ScreenCraft";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EXE: &str = "ScreenCraft.exe";
pub const UNINSTALLER: &str = "Deinstallieren.exe";
pub const README: &str = "LIESMICH.txt";
const UNINST_KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\ScreenCraft";

pub const MAGIC: &[u8; 8] = b"SCSETUP1";

/// The setup file is the setup program followed by ScreenCraft.exe, its length and a marker.
pub struct Payload {
    pub own: Vec<u8>,
    pub setup_len: usize,
}
impl Payload {
    pub fn read() -> Result<Payload, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let own = std::fs::read(&exe).map_err(|e| e.to_string())?;
        Self::parse(own)
    }
    fn parse(own: Vec<u8>) -> Result<Payload, String> {
        if own.len() < 20 || &own[own.len() - 8..] != MAGIC {
            return Err(
                "Die Setup-Datei ist unvollständig (ScreenCraft ist nicht enthalten).".into(),
            );
        }
        let n = u64::from_le_bytes(own[own.len() - 16..own.len() - 8].try_into().unwrap()) as usize;
        if n < 2 || n > own.len() - 18 {
            return Err("Die Setup-Datei ist beschädigt.".into());
        }
        let setup_len = own.len() - 16 - n;
        if !own.starts_with(b"MZ") || !own[setup_len..].starts_with(b"MZ") {
            return Err("Diese Setup-Datei enthält kein gültiges Windows-Programm.".into());
        }
        Ok(Payload { own, setup_len })
    }
    pub fn app(&self) -> &[u8] {
        &self.own[self.setup_len..self.own.len() - 16]
    }
    pub fn setup(&self) -> &[u8] {
        &self.own[..self.setup_len]
    }
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

// Use the system's known folders, independent of the calling user's environment.
fn system_folder(id: GUID, fallback: &str) -> PathBuf {
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None) {
            let path = PathBuf::from(std::ffi::OsString::from_wide(p.as_wide()));
            CoTaskMemFree(Some(p.0.cast()));
            return path;
        }
    }
    PathBuf::from(fallback)
}
pub fn windows_dir() -> PathBuf {
    system_folder(FOLDERID_Windows, r"C:\Windows")
}
pub fn program_files() -> PathBuf {
    system_folder(FOLDERID_ProgramFilesX64, r"C:\Program Files")
}
fn start_menu_link() -> PathBuf {
    system_folder(
        FOLDERID_CommonPrograms,
        r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs",
    )
    .join("ScreenCraft.lnk")
}
fn desktop_link() -> PathBuf {
    system_folder(FOLDERID_PublicDesktop, r"C:\Users\Public\Desktop").join("ScreenCraft.lnk")
}

/// Where ScreenCraft is installed already (for updates), else C:\Program Files\ScreenCraft.
pub fn default_dir() -> PathBuf {
    installed_dir().unwrap_or_else(|| program_files().join(APP_NAME))
}

pub fn installed_dir() -> Option<PathBuf> {
    installed_value("InstallLocation").map(PathBuf::from)
}

fn installed_value(name: &str) -> Option<String> {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(UNINST_KEY),
            0,
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let mut typ = REG_VALUE_TYPE::default();
        let r = RegQueryValueExW(
            key,
            &HSTRING::from(name),
            None,
            Some(&mut typ),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut len),
        );
        let _ = RegCloseKey(key);
        if r.is_err() || typ != REG_SZ {
            return None;
        }
        let n = (len as usize / 2).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..n])
            .trim_end_matches('\0')
            .to_string();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

fn set_str(key: HKEY, name: &str, val: &str) -> windows::core::Result<()> {
    let w: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes: Vec<u8> = w.iter().flat_map(|c| c.to_le_bytes()).collect();
    unsafe { RegSetValueExW(key, &HSTRING::from(name), 0, REG_SZ, Some(&bytes)).ok() }
}
fn set_dword(key: HKEY, name: &str, v: u32) -> windows::core::Result<()> {
    unsafe {
        RegSetValueExW(
            key,
            &HSTRING::from(name),
            0,
            REG_DWORD,
            Some(&v.to_le_bytes()),
        )
        .ok()
    }
}

fn write_uninstall_entry(dir: &Path, size_kb: u32) -> Result<(), String> {
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(UNINST_KEY),
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut key,
            None,
        )
        .ok()
        .map_err(|e| {
            format!(
                "Registrierung konnte nicht geschrieben werden: {}",
                e.message()
            )
        })?;
        let exe = dir.join(EXE);
        let un = dir.join(UNINSTALLER);
        let result = (|| -> windows::core::Result<()> {
            set_str(key, "UninstallString", &format!("\"{}\"", un.display()))?;
            set_str(
                key,
                "QuietUninstallString",
                &format!("\"{}\" /S", un.display()),
            )?;
            set_str(key, "DisplayName", APP_NAME)?;
            set_str(key, "DisplayVersion", VERSION)?;
            set_str(key, "Publisher", "ScreenCraft (Freeware)")?;
            set_str(key, "DisplayIcon", &format!("{},0", exe.display()))?;
            set_str(
                key,
                "Comments",
                "Bildschirmaufnahme und Bildbearbeitung – Freeware, ohne Konto",
            )?;
            set_dword(key, "NoModify", 1)?;
            set_dword(key, "NoRepair", 1)?;
            set_dword(key, "EstimatedSize", size_kb)?;
            set_str(key, "InstallLocation", &dir.display().to_string())
        })();
        let _ = RegCloseKey(key);
        result.map_err(|e| format!("Fehler beim Eintrag unter „Apps“. {}", e.message()))?;
    }
    Ok(())
}

fn make_shortcut(lnk: &Path, target: &Path, workdir: &Path, desc: &str) -> Result<(), String> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let run = || -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            link.SetPath(&HSTRING::from(target.as_os_str()))?;
            link.SetWorkingDirectory(&HSTRING::from(workdir.as_os_str()))?;
            link.SetDescription(&HSTRING::from(desc))?;
            link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
            let pf: IPersistFile = link.cast()?;
            pf.Save(&HSTRING::from(lnk.as_os_str()), true)?;
            Ok(())
        };
        let result = run();
        if init.is_ok() {
            CoUninitialize();
        }
        result.map_err(|e| {
            format!(
                "Verknüpfung {} konnte nicht erstellt werden. {}",
                lnk.display(),
                e.message()
            )
        })
    }
}

// An existing shortcut only belongs to this installation if its raw target
// matches. Never resolve or execute the target when checking a link.
fn shortcut_points_to(link: &Path, target: &Path) -> bool {
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let check = || -> windows::core::Result<bool> {
            let item: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let file: IPersistFile = item.cast()?;
            file.Load(&HSTRING::from(link.as_os_str()), STGM_READ)?;
            let mut raw = vec![0u16; 32768];
            item.GetPath(&mut raw, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)?;
            let n = raw.iter().position(|&x| x == 0).unwrap_or(raw.len());
            Ok(String::from_utf16_lossy(&raw[..n]).eq_ignore_ascii_case(&target.to_string_lossy()))
        };
        let ok = check().unwrap_or(false);
        if init.is_ok() {
            CoUninitialize();
        }
        ok
    }
}

enum ShortcutAction {
    Create,
    Remove,
    Keep,
}

fn shortcut_action(link: &Path, dir: &Path, want: bool) -> Result<ShortcutAction, String> {
    let exe = dir.join(EXE);
    let existing = match link.symlink_metadata() {
        Ok(meta) => Some(meta),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    if let Some(meta) = existing {
        let ours = meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
            && shortcut_points_to(link, &exe);
        return match (ours, want) {
            (false, true) => Err(format!(
                "Die Verknüpfung {} ist bereits anderweitig belegt.",
                link.display()
            )),
            (true, false) => Ok(ShortcutAction::Remove),
            _ => Ok(ShortcutAction::Keep),
        };
    }
    Ok(if want {
        ShortcutAction::Create
    } else {
        ShortcutAction::Keep
    })
}

fn sync_shortcut(link: &Path, dir: &Path, want: bool) -> Result<(), String> {
    match shortcut_action(link, dir, want)? {
        ShortcutAction::Keep => Ok(()),
        ShortcutAction::Remove => remove_if_present(link),
        ShortcutAction::Create => make_shortcut(
            link,
            &dir.join(EXE),
            dir,
            "ScreenCraft – Bildschirmaufnahme und Bildbearbeitung",
        ),
    }
}

pub struct Options {
    pub dir: PathBuf,
    pub desktop: bool,
    pub start_menu: bool,
}

const README_TEXT: &str = concat!(
    "ScreenCraft ",
    env!("CARGO_PKG_VERSION"),
    r#" – Bildschirmaufnahme und Bildbearbeitung

ScreenCraft ist kostenlos und benötigt kein Konto.
Starten Sie eine Aufnahme mit der Druck-Taste oder der Schaltfläche „Aufnahme“.
Sie können das Tastenkürzel in den Einstellungen ändern.

Ihre Einstellungen finden Sie unter %LOCALAPPDATA%\ScreenCraft.
Hinweise zum Umgang mit Aufnahmen stehen in ScreenCraft-Datenschutz.md.
Die Lizenzen der verwendeten Bibliotheken stehen in ScreenCraft-Lizenzen.txt.

Entfernen Sie ScreenCraft über Windows-Einstellungen > Apps > ScreenCraft.
Ihre Aufnahmen und Einstellungen bleiben dabei erhalten.

Stille Installation für Administratoren
  ScreenCraft-Setup.exe /S
  ScreenCraft-Setup.exe /S /D=D:\Tools\ScreenCraft /NODESKTOP /NOSTARTMENU
Stille Deinstallation im Installationsordner
  Deinstallieren.exe /S
"#
);

const DOCS: &[(&str, &[u8])] = &[
    (README, README_TEXT.as_bytes()),
    ("ScreenCraft-Lizenz.txt", include_bytes!("../../LICENSE")),
    (
        "ScreenCraft-Datenschutz.md",
        include_bytes!("../../DATENSCHUTZ.md"),
    ),
    (
        "ScreenCraft-Lizenzen.txt",
        include_bytes!("../../THIRD_PARTY_NOTICES.txt"),
    ),
];

fn local_install_path(dir: &Path) -> bool {
    let mut parts = dir.components();
    matches!(parts.next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
        && matches!(parts.next(), Some(Component::RootDir))
        && dir.file_name().is_some()
        && parts.all(|part| {
            matches!(part, Component::Normal(name) if {
                let s = name.to_string_lossy();
                !s.ends_with([' ', '.']) && !s.contains([':', '<', '>', '|', '"', '?', '*'])
            })
        })
}

fn validate_dir(dir: &Path) -> Result<(), String> {
    if !local_install_path(dir) {
        return Err("Wählen Sie einen absoluten, lokalen Unterordner.".into());
    }
    for path in dir.ancestors() {
        match path.symlink_metadata() {
            Ok(m) if m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            _ => return Err(format!("{} ist kein regulärer Ordner.", path.display())),
        }
    }
    Ok(())
}

// Replace whole files using a fresh sibling, never truncate a pre-existing
// hard link, and do not terminate a running copy with unsaved captures.
fn put_file(path: &Path, data: &[u8], update: bool) -> Result<(), String> {
    let tmp = path.with_extension(format!("{}.new", std::process::id()));
    let mut file = std::fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let result = file.write_all(data).and_then(|_| file.sync_all());
    drop(file);
    let result = result.map_err(|e| e.to_string()).and_then(|_| {
        if update {
            std::fs::rename(&tmp, path).map_err(|e| e.to_string())
        } else {
            // MoveFileW never overwrites an existing destination.
            move_new(&tmp, path)
        }
    });
    if let Err(e) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "{} konnte nicht geschrieben werden. {}",
            path.display(),
            e
        ));
    }
    Ok(())
}

fn move_new(src: &Path, dst: &Path) -> Result<(), String> {
    unsafe {
        MoveFileW(
            &HSTRING::from(src.as_os_str()),
            &HSTRING::from(dst.as_os_str()),
        )
        .map_err(|e| e.message())
    }
}

// On update, preserve local edits even to files whose names belong to the
// package. The README and privacy notice also carry the old version number.
fn edited_doc(path: &Path, original: &[u8], version: Option<&str>) -> bool {
    let matches = |expected: &[u8]| {
        path.metadata()
            .is_ok_and(|m| m.len() == expected.len() as u64)
            && std::fs::read(path).is_ok_and(|bytes| bytes == expected)
    };
    if matches(original) {
        return false;
    }
    if let (Some(old), Ok(text)) = (version, std::str::from_utf8(original)) {
        if text.lines().next().is_some_and(|s| s.contains(VERSION)) {
            return !matches(text.replacen(VERSION, old, 1).as_bytes());
        }
    }
    true
}

struct WrittenFile {
    path: PathBuf,
    backup: Option<PathBuf>,
    keep_backup: bool,
}

fn backup_file(path: &Path, dest: &Path) -> std::io::Result<()> {
    // A hard link is enough because put_file replaces whole files. On
    // volumes without hard links, copy without overwriting existing files.
    if std::fs::hard_link(path, dest).is_ok() {
        return Ok(());
    }
    let mut source = std::fs::File::open(path)?;
    let mut out = std::fs::File::create_new(dest)?;
    let result = std::io::copy(&mut source, &mut out).and_then(|_| out.sync_all());
    drop(out);
    if result.is_err() {
        let _ = remove_if_present(dest);
    }
    result
}

// Keep the previous files until the entire package has been written and
// registered. A file in use or a full disk must not leave a mixed version.
fn copy_package(
    dir: &Path,
    p: &Payload,
    update: bool,
    old_version: Option<&str>,
    register: impl FnOnce(u32) -> Result<(), String>,
) -> Result<Option<PathBuf>, String> {
    let pid = std::process::id();
    let mut backup_dir = dir.join(format!("ScreenCraft-{pid}.bak"));
    if update {
        // A previous update may have kept a backup under the same process ID.
        for n in 1.. {
            match std::fs::create_dir(&backup_dir) {
                Ok(()) => break,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n <= 100 => {
                    backup_dir = dir.join(format!("ScreenCraft-{pid}-{n}.bak"));
                }
                Err(e) => {
                    return Err(format!(
                        "Sicherung {} fehlgeschlagen. {e}",
                        backup_dir.display()
                    ))
                }
            }
        }
    }
    let files = [(EXE, p.app()), (UNINSTALLER, p.setup())];
    let mut written = Vec::new();
    let result = (|| {
        let mut size = 0;
        for &(name, data) in files.iter().chain(DOCS.iter()) {
            size += data.len();
            let path = dir.join(name);
            let mut backup = None;
            let mut keep_backup = false;
            if update {
                match path.symlink_metadata() {
                    Ok(m)
                        if m.is_file()
                            && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 =>
                    {
                        let dest = backup_dir.join(name);
                        backup_file(&path, &dest).map_err(|e| {
                            format!("Sicherung von {} fehlgeschlagen. {e}", path.display())
                        })?;
                        keep_backup = name != EXE
                            && name != UNINSTALLER
                            && edited_doc(&dest, data, old_version);
                        backup = Some(dest);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                    _ => return Err(format!("{} ist keine reguläre Datei.", path.display())),
                }
            }
            if let Err(e) = put_file(&path, data, backup.is_some()) {
                if let Some(b) = backup {
                    let _ = remove_if_present(&b);
                }
                return Err(e);
            }
            written.push(WrittenFile {
                path,
                backup,
                keep_backup,
            });
        }
        register((size / 1024) as u32)
    })();

    let mut restore_failed = false;
    for file in written.into_iter().rev() {
        if result.is_err() {
            restore_failed |= match file.backup {
                Some(b) => std::fs::rename(b, &file.path).is_err(),
                None => remove_if_present(&file.path).is_err(),
            };
        } else if let Some(b) = file.backup.filter(|_| !file.keep_backup) {
            let _ = remove_if_present(&b);
        }
    }
    let kept = update && std::fs::remove_dir(&backup_dir).is_err();
    if let Err(e) = result {
        return Err(if restore_failed || kept {
            format!("{e} Bitte prüfen Sie die Dateien in {}.", dir.display())
        } else {
            e
        });
    }
    Ok(kept.then_some(backup_dir))
}

pub fn install(
    p: &Payload,
    o: &Options,
    progress: &mut dyn FnMut(f32, &str),
) -> Result<Option<PathBuf>, String> {
    progress(0.05, "Installationsordner wird geprüft …");
    validate_dir(&o.dir)?;
    let installed = installed_dir();
    if installed.as_ref().is_some_and(|d| d != &o.dir) {
        return Err(
            "Entfernen Sie zuerst die vorhandene Installation, um den Ordner zu wechseln.".into(),
        );
    }
    std::fs::create_dir_all(&o.dir).map_err(|e| {
        format!(
            "Ordner {} konnte nicht angelegt werden. {}",
            o.dir.display(),
            e
        )
    })?;
    validate_dir(&o.dir)?;
    let update = installed.is_some();
    if !update
        && std::fs::read_dir(&o.dir)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err(
            "Dieser Ordner ist nicht leer. Wählen Sie einen eigenen Ordner für ScreenCraft.".into(),
        );
    }
    // Detect name conflicts before modifying the installation or registry.
    // Check ownership again immediately before changing each shortcut.
    let start = start_menu_link();
    let desktop = desktop_link();
    shortcut_action(&start, &o.dir, o.start_menu)?;
    shortcut_action(&desktop, &o.dir, o.desktop)?;
    progress(0.3, "Programm und Hinweise werden kopiert …");
    let old_version = installed_value("DisplayVersion");
    let backup = copy_package(&o.dir, p, update, old_version.as_deref(), |size| {
        progress(0.7, "Eintrag unter „Apps“ wird angelegt …");
        write_uninstall_entry(&o.dir, size)
    })?;
    progress(0.85, "Verknüpfungen werden erstellt …");
    sync_shortcut(&start, &o.dir, o.start_menu)?;
    sync_shortcut(&desktop, &o.dir, o.desktop)?;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    progress(1.0, "Fertig");
    Ok(backup)
}

fn remove_if_present(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{} konnte nicht entfernt werden. Schließen Sie ScreenCraft und versuchen Sie es erneut. {}", path.display(), e)),
    }
}

pub fn uninstall(dir: &Path) -> Result<(), String> {
    validate_dir(dir)?;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    if installed_dir().as_deref() != Some(dir) || me != dir.join(UNINSTALLER) {
        return Err(
            "Bitte verwenden Sie die Deinstallation über Windows-Einstellungen › Apps.".into(),
        );
    }
    remove_if_present(&dir.join(EXE))?;
    sync_shortcut(&start_menu_link(), dir, false)?;
    sync_shortcut(&desktop_link(), dir, false)?;
    remove_unchanged_docs(dir)?;

    // Never start elevated software from a user-writable temporary directory.
    // Rename in place so the delayed removal cannot hit a new installation.
    let pending = dir.join(format!("ScreenCraft-{}.old", std::process::id()));
    move_new(&me, &pending)?;
    unsafe {
        let queue = MoveFileExW(
            &HSTRING::from(pending.as_os_str()),
            PCWSTR::null(),
            MOVEFILE_DELAY_UNTIL_REBOOT,
        );
        if let Err(e) = queue {
            let _ = move_new(&pending, &me);
            return Err(e.message());
        }
        if let Err(e) = RegDeleteKeyW(HKEY_LOCAL_MACHINE, &HSTRING::from(UNINST_KEY)).ok() {
            let _ = move_new(&pending, &me);
            return Err(e.message());
        }
        // Windows only removes the directory if it is empty.
        let _ = MoveFileExW(
            &HSTRING::from(dir.as_os_str()),
            PCWSTR::null(),
            MOVEFILE_DELAY_UNTIL_REBOOT,
        );
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

fn remove_unchanged_docs(dir: &Path) -> Result<(), String> {
    for (name, original) in DOCS {
        let path = dir.join(name);
        // Never follow a redirected path and preserve locally edited documents.
        let Ok(meta) = path.symlink_metadata() else {
            continue;
        };
        if meta.is_file()
            && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0
            && meta.len() == original.len() as u64
            && std::fs::read(&path).is_ok_and(|bytes| bytes == *original)
        {
            remove_if_present(&path)?;
        }
    }
    Ok(())
}

pub fn launch_app(dir: &Path) {
    // started through Explorer so ScreenCraft runs with normal (not administrator) rights
    let _ = std::process::Command::new(windows_dir().join("explorer.exe"))
        .arg(dir.join(EXE))
        .spawn();
}

pub fn message(title: &str, text: &str, error: bool) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe {
        MessageBoxW(
            None,
            &HSTRING::from(text),
            &HSTRING::from(title),
            if error {
                MB_ICONERROR
            } else {
                MB_ICONINFORMATION
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_invalid_or_ambiguous_destinations() {
        assert!(local_install_path(Path::new(
            r"C:\Program Files\ScreenCraft"
        )));
        for dir in [
            r"C:\",
            r".\local",
            r"C:\App\..\Windows",
            r"\\share\app",
            r"D:\app.",
            r"D:\app:name",
        ] {
            assert!(!local_install_path(Path::new(dir)), "{dir}");
        }
    }

    #[test]
    fn check_setup_trailer_and_bounds() {
        let mut bytes = b"MZinstallerMZapp".to_vec();
        bytes.extend(5u64.to_le_bytes());
        bytes.extend(MAGIC);
        let p = Payload::parse(bytes.clone()).unwrap();
        assert_eq!(p.setup(), b"MZinstaller");
        assert_eq!(p.app(), b"MZapp");
        let n = bytes.len() - 16;
        bytes[n..n + 8].fill(255);
        assert!(Payload::parse(bytes).is_err());
        assert!(Payload::parse(Vec::new()).is_err());
    }

    #[test]
    fn new_install_does_not_replace_an_existing_file() {
        let dir = scratch("package");
        let path = dir.join("sample.txt");
        put_file(&path, b"example", false).unwrap();
        assert!(put_file(&path, b"other", false).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"example");
        put_file(&path, b"updated", true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"updated");
        remove_if_present(&path).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    fn scratch(name: &str) -> PathBuf {
        let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        std::fs::create_dir_all(&target).unwrap();
        let dir = target.join(format!("{}-test-{}", name, std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    fn sample_package() -> Payload {
        let mut bytes = b"MZinstallerMZapp".to_vec();
        bytes.extend(5u64.to_le_bytes());
        bytes.extend(MAGIC);
        Payload::parse(bytes).unwrap()
    }

    #[test]
    fn failed_first_registration_allows_retry() {
        let dir = scratch("retry");
        let p = sample_package();
        let result = copy_package(&dir, &p, false, None, |_| Err("registration".into()));
        assert_eq!(result.unwrap_err(), "registration");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        let result = copy_package(&dir, &p, false, None, |size| {
            assert!(size > 0);
            Ok(())
        });
        assert_eq!(result.unwrap(), None);
        assert_eq!(std::fs::read(dir.join(EXE)).unwrap(), p.app());
        assert_eq!(std::fs::read(dir.join(UNINSTALLER)).unwrap(), p.setup());
        remove_if_present(&dir.join(EXE)).unwrap();
        remove_if_present(&dir.join(UNINSTALLER)).unwrap();
        remove_unchanged_docs(&dir).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn failed_update_restores_files_and_preserves_unrelated_data() {
        let dir = scratch("rollback");
        let originals = [
            (EXE, "previous app"),
            (UNINSTALLER, "previous uninstaller"),
            (README, "local edits"),
            ("Screenshot.png", "user image"),
        ];
        for (name, data) in originals {
            std::fs::write(dir.join(name), data).unwrap();
        }
        let result = copy_package(&dir, &sample_package(), true, None, |_| {
            Err("registration".into())
        });
        assert_eq!(result.unwrap_err(), "registration");
        for (name, data) in originals {
            let path = dir.join(name);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), data);
            remove_if_present(&path).unwrap();
        }
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn locked_second_file_does_not_leave_a_mixed_version() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = scratch("locked");
        let app = dir.join(EXE);
        let uninstaller = dir.join(UNINSTALLER);
        std::fs::write(&app, b"old app").unwrap();
        std::fs::write(&uninstaller, b"old setup").unwrap();
        let lock = std::fs::File::options()
            .read(true)
            .share_mode(0)
            .open(&uninstaller)
            .unwrap();
        let result = copy_package(&dir, &sample_package(), true, None, |_| {
            panic!("unexpected registration")
        });
        assert!(result.is_err());
        drop(lock);
        assert_eq!(std::fs::read(&app).unwrap(), b"old app");
        assert_eq!(std::fs::read(&uninstaller).unwrap(), b"old setup");
        remove_if_present(&app).unwrap();
        remove_if_present(&uninstaller).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn update_keeps_only_modified_documents_in_backup() {
        let dir = scratch("edited");
        let previous = "1.0.0";
        std::fs::write(dir.join(README), README_TEXT.replacen(VERSION, previous, 1)).unwrap();
        let license = DOCS[1].0;
        std::fs::write(dir.join(license), b"local notes").unwrap();
        let backup = copy_package(&dir, &sample_package(), true, Some(previous), |_| Ok(()))
            .unwrap()
            .unwrap();
        let next = copy_package(&dir, &sample_package(), true, Some(VERSION), |_| Ok(())).unwrap();
        assert!(next.is_none());
        assert_eq!(std::fs::read(dir.join(license)).unwrap(), DOCS[1].1);
        assert_eq!(
            std::fs::read(dir.join(README)).unwrap(),
            README_TEXT.as_bytes()
        );
        remove_unchanged_docs(&dir).unwrap();
        assert_eq!(std::fs::read(backup.join(license)).unwrap(), b"local notes");
        remove_if_present(&backup.join(license)).unwrap();
        std::fs::remove_dir(&backup).unwrap();
        remove_if_present(&dir.join(EXE)).unwrap();
        remove_if_present(&dir.join(UNINSTALLER)).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn shortcut_preflight_is_read_only() {
        let dir = scratch("preflight");
        let link = dir.join("ScreenCraft.lnk");
        assert!(matches!(
            shortcut_action(&link, &dir, true),
            Ok(ShortcutAction::Create)
        ));
        assert!(!link.exists());
        std::fs::write(&link, b"foreign").unwrap();
        assert!(shortcut_action(&link, &dir, true).is_err());
        assert!(matches!(
            shortcut_action(&link, &dir, false),
            Ok(ShortcutAction::Keep)
        ));
        assert_eq!(std::fs::read(&link).unwrap(), b"foreign");
        remove_if_present(&link).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn uninstall_keeps_modified_documents() {
        let dir = scratch("docs");
        let modified = dir.join(README);
        let mut edited = README_TEXT.as_bytes().to_vec();
        edited[0] = b'#';
        put_file(&modified, &edited, false).unwrap();
        let original = dir.join(DOCS[1].0);
        put_file(&original, DOCS[1].1, false).unwrap();
        remove_unchanged_docs(&dir).unwrap();
        assert_eq!(std::fs::read(&modified).unwrap(), edited);
        assert!(!original.exists());
        remove_if_present(&modified).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn only_remove_our_own_shortcut() {
        let dir = scratch("shortcut");
        let link = dir.join("Test.lnk");
        sync_shortcut(&link, &dir, true).unwrap();
        let unrelated = dir.join("unrelated");
        sync_shortcut(&link, &unrelated, false).unwrap();
        assert!(link.exists());
        assert!(sync_shortcut(&link, &unrelated, true).is_err());
        sync_shortcut(&link, &dir, false).unwrap();
        assert!(!link.exists());
        std::fs::remove_dir(&dir).unwrap();
    }
}
