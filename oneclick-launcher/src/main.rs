#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const MARKER: &[u8] = b"DUCKTRACK_PAYLOAD_ZIP_V2";

fn app_base_dir() -> PathBuf {
    env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| env::temp_dir())
}

fn show_error(message: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let title: Vec<u16> = "DuckTrack".encode_utf16().chain(std::iter::once(0)).collect();
        let body: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                body.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    #[cfg(not(windows))]
    eprintln!("{}", message);
}

fn log_path() -> PathBuf {
    app_base_dir()
        .join("DuckTrack-OneClick")
        .join("launcher.log")
}

fn log_line(message: &str) {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default();
    let line = format!("[{}] {}\n", ts, message);
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
}

fn webview2_exists() -> bool {
    let program_files_x86 = env::var("ProgramFiles(x86)").unwrap_or_default();
    let program_files = env::var("ProgramFiles").unwrap_or_default();
    let local_app_data = env::var("LOCALAPPDATA").unwrap_or_default();
    let candidates = [
        PathBuf::from(&program_files_x86)
            .join("Microsoft")
            .join("EdgeWebView")
            .join("Application"),
        PathBuf::from(&program_files)
            .join("Microsoft")
            .join("EdgeWebView")
            .join("Application"),
        PathBuf::from(&local_app_data)
            .join("Microsoft")
            .join("EdgeWebView")
            .join("Application"),
    ];

    if candidates.iter().any(|p| p.exists()) {
        return true;
    }

    let keys = [
        r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{F1E7B3D8-0B1F-4CBB-85B0-1E8A05C8F5A5}",
        r"HKLM\Software\Microsoft\EdgeUpdate\Clients\{F1E7B3D8-0B1F-4CBB-85B0-1E8A05C8F5A5}",
        r"HKLM\Software\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F1E7B3D8-0B1F-4CBB-85B0-1E8A05C8F5A5}",
    ];
    keys.iter().any(|key| {
        Command::new("reg")
            .arg("query")
            .arg(key)
            .arg("/v")
            .arg("pv")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    })
}

fn read_payload(zip_path: &Path) -> io::Result<u64> {
    log_line("reading embedded payload");
    let exe_path = env::current_exe()?;
    let mut exe = fs::File::open(exe_path)?;
    let len = exe.metadata()?.len();
    let footer_len = MARKER.len() as u64 + 8;
    if len <= footer_len {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "embedded payload footer not found",
        ));
    }

    exe.seek(SeekFrom::End(-(footer_len as i64)))?;
    let mut marker = vec![0; MARKER.len()];
    exe.read_exact(&mut marker)?;
    if marker != MARKER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "embedded payload marker not found",
        ));
    }

    let mut len_buf = [0u8; 8];
    exe.read_exact(&mut len_buf)?;
    let payload_len = u64::from_le_bytes(len_buf);
    if payload_len == 0 || payload_len > len - footer_len {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "embedded payload length is invalid",
        ));
    }
    let payload_start = len - footer_len - payload_len;

    exe.seek(SeekFrom::Start(payload_start))?;
    if let Some(parent) = zip_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut zip = fs::File::create(zip_path)?;
    let mut remaining = payload_len;
    let mut buffer = vec![0u8; 1024 * 1024];
    while remaining > 0 {
        let chunk = remaining.min(buffer.len() as u64) as usize;
        exe.read_exact(&mut buffer[..chunk])?;
        std::io::Write::write_all(&mut zip, &buffer[..chunk])?;
        remaining -= chunk as u64;
    }

    Ok(payload_len)
}

fn install_dir(app_base: &Path, payload_len: u64) -> PathBuf {
    app_base.join(format!("DuckTrack-Green-{}", payload_len))
}

fn installed_marker(app_dir: &Path) -> PathBuf {
    app_dir.join(".ducktrack_payload_size")
}

fn is_existing_install_valid(app_dir: &Path, payload_len: u64) -> bool {
    let exe = app_dir.join("ducktrack-annotator.exe");
    let backend = app_dir.join("backend").join("DuckTrack.exe");
    let marker = installed_marker(app_dir);
    if !exe.exists() || !backend.exists() || !marker.exists() {
        return false;
    }
    match fs::read_to_string(marker) {
        Ok(text) => text.trim() == payload_len.to_string(),
        Err(_) => false,
    }
}

fn validate_install(app_dir: &Path) -> io::Result<()> {
    let required = [
        app_dir.join("ducktrack-annotator.exe"),
        app_dir
            .join("webview2_fixed")
            .join("Microsoft.WebView2.FixedVersionRuntime.149.0.4022.69.x64")
            .join("msedgewebview2.exe"),
    ];
    for path in required {
        let exists = path.exists();
        log_line(&format!("validate {} exists={}", path.display(), exists));
        if !exists {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("missing {}", path.display()),
            ));
        }
    }
    let backend_primary = app_dir.join("backend").join("ducktrack-backend.exe");
    let backend_fallback = app_dir.join("backend").join("DuckTrack.exe");
    log_line(&format!(
        "validate {} exists={}",
        backend_primary.display(),
        backend_primary.exists()
    ));
    log_line(&format!(
        "validate {} exists={}",
        backend_fallback.display(),
        backend_fallback.exists()
    ));
    if !backend_primary.exists() && !backend_fallback.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "missing backend executable; expected {} or {}",
                backend_primary.display(),
                backend_fallback.display()
            ),
        ));
    }
    Ok(())
}

fn extract_zip(zip_path: &Path, app_base: &Path, app_dir: &Path, payload_len: u64) -> io::Result<()> {
    log_line("extracting package");
    let target = app_dir;
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    fs::create_dir_all(app_base)?;

    log_line("extracting package with embedded zip reader");
    let zip_file = fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(zip_file)
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;

    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err.to_string()))?;
        let Some(enclosed_name) = file.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = match enclosed_name.strip_prefix("DuckTrack-Green") {
            Ok(rel) => target.join(rel),
            Err(_) => app_base.join(enclosed_name),
        };

        if file.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut out_file = fs::File::create(&out_path)?;
        io::copy(&mut file, &mut out_file)?;
    }

    validate_install(&target)?;
    fs::write(installed_marker(&target), payload_len.to_string())
}

fn ensure_install(zip_path: &Path, app_base: &Path, app_dir: &Path, payload_len: u64) -> io::Result<()> {
    if is_existing_install_valid(app_dir, payload_len) {
        log_line("existing install is valid; skipping extract");
        return Ok(());
    }

    match extract_zip(zip_path, app_base, app_dir, payload_len) {
        Ok(()) => {
            log_line("package extracted");
            Ok(())
        }
        Err(err)
            if app_dir.join("ducktrack-annotator.exe").exists()
                && (
                    app_dir.join("backend").join("ducktrack-backend.exe").exists()
                    || app_dir.join("backend").join("DuckTrack.exe").exists()
                ) =>
        {
            // If the previous app is still closing, Windows may deny replacing
            // files. Start the existing install instead of failing the launch.
            log_line(&format!(
                "update skipped because existing files are locked: {}",
                err
            ));
            Ok(())
        }
        Err(err) => Err(err),
    }
}

fn start_app(app_dir: &Path) -> io::Result<()> {
    let exe = app_dir.join("ducktrack-annotator.exe");
    let backend_primary = app_dir.join("backend").join("ducktrack-backend.exe");
    let backend_fallback = app_dir.join("backend").join("DuckTrack.exe");
    let bundled_webview2 = app_dir
        .join("webview2_fixed")
        .join("Microsoft.WebView2.FixedVersionRuntime.149.0.4022.69.x64");
    if !exe.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("missing {}", exe.display()),
        ));
    }
    if !backend_primary.exists() && !backend_fallback.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "missing backend executable; expected {} or {}",
                backend_primary.display(),
                backend_fallback.display()
            ),
        ));
    }
    let has_bundled_webview2 = bundled_webview2.join("msedgewebview2.exe").exists();
    let has_webview2 = has_bundled_webview2 || webview2_exists();
    if has_bundled_webview2 {
        log_line(&format!(
            "using bundled WebView2 runtime: {}",
            bundled_webview2.display()
        ));
    }
    if !has_webview2 {
        log_line("warning: Microsoft Edge WebView2 Runtime was not detected");
    }

    log_line(&format!("starting frontend: {}", exe.display()));
    let mut command = Command::new(exe);
    command
        .env("DUCKTRACK_PREFER_NATIVE_BACKEND", "1")
        .env("DUCKTRACK_ALLOW_NATIVE_BACKEND", "1")
        .env("DUCKTRACK_OA_ENABLED", "0")
        .env("DUCKTRACK_BACKEND_PORT", "18765")
        .env("DUCKTRACK_BACKEND_URL", "http://127.0.0.1:18765")
        .current_dir(app_dir);
    if has_bundled_webview2 {
        command.env(
            "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER",
            bundled_webview2.to_string_lossy().to_string(),
        );
    }
    let _child = command.spawn()?;
    log_line("frontend process launched");
    Ok(())
}

fn main() {
    log_line("launcher started");
    let app_base = app_base_dir();
    let cache_dir = app_base.join("DuckTrack-OneClick");
    let zip_path = cache_dir.join("DuckTrack-Green.zip");

    let payload_len = match read_payload(&zip_path) {
        Ok(len) => len,
        Err(err) => {
            log_line(&format!("payload read failed: {}", err));
            show_error(&format!("Failed to read DuckTrack package:\n{}", err));
            return;
        }
    };
    let app_dir = install_dir(&app_base, payload_len);
    log_line(&format!("install dir: {}", app_dir.display()));

    if let Err(err) = ensure_install(&zip_path, &app_base, &app_dir, payload_len) {
        log_line(&format!("extract failed: {}", err));
        show_error(&format!("Failed to extract DuckTrack:\n{}", err));
        return;
    }
    if let Err(err) = start_app(&app_dir) {
        log_line(&format!("start failed: {}", err));
        show_error(&format!(
            "Failed to start DuckTrack:\n{}\n\nLog: {}",
            err,
            log_path().display()
        ));
    }
}
