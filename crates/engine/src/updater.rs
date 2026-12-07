//! Automatic background update checker, downloader, SHA-256 verifier, and cross-platform installer
//! powered by GitHub Releases (`https://github.com/LinhPhan9605/jump-server/releases`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use jump_core::{CoreResult, JumpError};

use crate::tunnel::{build_augmented_path, resolve_executable};

pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/LinhPhan9605/jump-server/releases/latest";
pub const GITHUB_RELEASES_PAGE: &str = "https://github.com/LinhPhan9605/jump-server/releases";
const SHA256SUMS_ASSET_NAME: &str = "SHA256SUMS.txt";

/// Current lifecycle state of the background auto-updater.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateState {
    Idle,
    Checking,
    UpToDate {
        current_version: String,
    },
    Downloading {
        version: String,
    },
    ReadyToInstall {
        version: String,
        staged_path: PathBuf,
        stage_root: PathBuf,
        release_url: String,
    },
    Installing {
        version: String,
    },
    Error {
        message: String,
    },
}

impl UpdateState {
    pub const fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading { .. } | Self::Installing { .. }
        )
    }
}

/// Parsed metadata from GitHub's `/releases/latest` JSON endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub release_url: String,
    pub asset_name: String,
    pub asset_download_url: String,
    pub sha256sums_url: Option<String>,
}

/// Thread-safe controller for startup & manual auto-updates.
#[derive(Debug, Clone)]
pub struct UpdateManager {
    state: Arc<Mutex<UpdateState>>,
    dismissed: bool,
}

impl Default for UpdateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateManager {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(UpdateState::Idle)),
            dismissed: false,
        }
    }

    pub fn state(&self) -> UpdateState {
        self.state
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateState::Idle)
    }

    pub fn is_busy(&self) -> bool {
        self.state().is_busy()
    }

    pub fn is_dismissed(&self) -> bool {
        self.dismissed
    }

    pub fn dismiss_banner(&mut self) {
        self.dismissed = true;
    }

    /// Starts a non-blocking background thread that checks GitHub Releases for a newer version
    /// and automatically downloads + verifies + stages the platform installer when available.
    ///
    /// When `silent_on_error` is `true` (used on app startup), offline/network failures stay quiet
    /// (`UpdateState::Idle`) so the user is never interrupted when working without internet.
    pub fn start_check_and_download(&mut self, current_version: &str, silent_on_error: bool) {
        if self.is_busy() {
            return;
        }
        self.dismissed = false;
        set_state(&self.state, UpdateState::Checking);

        let state_arc = Arc::clone(&self.state);
        let current = current_version.trim().to_string();

        let _ = thread::Builder::new()
            .name("jump-auto-updater".to_string())
            .spawn(move || {
                match check_and_stage_update(&current, &state_arc) {
                    Ok(Some(ready)) => set_state(&state_arc, ready),
                    Ok(None) => {
                        if silent_on_error {
                            set_state(&state_arc, UpdateState::Idle);
                        } else {
                            set_state(
                                &state_arc,
                                UpdateState::UpToDate {
                                    current_version: current,
                                },
                            );
                        }
                    }
                    Err(err) => {
                        if silent_on_error {
                            set_state(&state_arc, UpdateState::Idle);
                        } else {
                            set_state(
                                &state_arc,
                                UpdateState::Error {
                                    message: err.to_string(),
                                },
                            );
                        }
                    }
                }
            });
    }

    /// Launches a detached platform installer helper that waits for the current process to exit,
    /// replaces the application with the staged new version, and relaunches JumpServer.
    pub fn apply_staged_update_and_relaunch(&mut self) -> CoreResult<String> {
        let current = self.state();
        let UpdateState::ReadyToInstall {
            version,
            staged_path,
            stage_root,
            ..
        } = current
        else {
            return Err(JumpError::InvalidInput(
                "Chưa có bản cập nhật nào sẵn sàng để cài đặt".to_string(),
            ));
        };

        set_state(
            &self.state,
            UpdateState::Installing {
                version: version.clone(),
            },
        );

        if let Err(err) = spawn_platform_installer(&staged_path, &stage_root) {
            set_state(
                &self.state,
                UpdateState::Error {
                    message: err.to_string(),
                },
            );
            return Err(err);
        }

        Ok(version)
    }
}

fn set_state(slot: &Arc<Mutex<UpdateState>>, next: UpdateState) {
    if let Ok(mut guard) = slot.lock() {
        *guard = next;
    }
}

fn check_and_stage_update(
    current_version: &str,
    state_arc: &Arc<Mutex<UpdateState>>,
) -> CoreResult<Option<UpdateState>> {
    let raw_json = fetch_url_text(GITHUB_LATEST_RELEASE_API)?;
    let Some(release) = parse_github_release_json(&raw_json, platform_asset_name())? else {
        return Ok(None);
    };

    if !is_newer_version(current_version, &release.version) {
        return Ok(None);
    }

    set_state(
        state_arc,
        UpdateState::Downloading {
            version: release.version.clone(),
        },
    );

    let safe_ver = sanitize_path_token(&release.version);
    let pid = std::process::id();
    let stage_root = std::env::temp_dir().join(format!("jump-server-update-{safe_ver}-{pid}"));
    let _ = fs::remove_dir_all(&stage_root);
    fs::create_dir_all(&stage_root).map_err(|e| {
        JumpError::IoError(format!(
            "không thể tạo thư mục tạm tải bản cập nhật: {e}"
        ))
    })?;

    let archive_path = stage_root.join(&release.asset_name);
    if let Err(err) = download_url_to_file(&release.asset_download_url, &archive_path) {
        let _ = fs::remove_dir_all(&stage_root);
        return Err(err);
    }

    // Verify SHA-256 checksum whenever SHA256SUMS.txt is published in the GitHub Release.
    if let Some(sums_url) = &release.sha256sums_url
        && let Ok(sums_text) = fetch_url_text(sums_url)
        && let Some(expected_hash) = find_expected_sha256(&sums_text, &release.asset_name)
    {
        let actual_hash = compute_file_sha256(&archive_path)?;
        if actual_hash != expected_hash {
            let _ = fs::remove_dir_all(&stage_root);
            return Err(JumpError::ProcessError(
                "Mã kiểm tra SHA-256 không khớp — đã huỷ cập nhật để đảm bảo an toàn".to_string(),
            ));
        }
    }

    let extract_dir = stage_root.join("extracted");
    fs::create_dir_all(&extract_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&stage_root);
        JumpError::IoError(format!("không thể tạo thư mục giải nén cập nhật: {e}"))
    })?;

    let staged_path = match extract_and_locate_payload(&archive_path, &extract_dir) {
        Ok(p) => p,
        Err(err) => {
            let _ = fs::remove_dir_all(&stage_root);
            return Err(err);
        }
    };

    Ok(Some(UpdateState::ReadyToInstall {
        version: release.version,
        staged_path,
        stage_root,
        release_url: release.release_url,
    }))
}

/// Returns the expected GitHub Release installer archive name for the current OS.
pub const fn platform_asset_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "installer-macos-latest.zip"
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        "installer-ubuntu-latest.tar.gz"
    }
    #[cfg(target_os = "windows")]
    {
        "installer-windows-latest.zip"
    }
}

/// Parses a semantic version string (e.g. `v0.2.4`, `0.2.4`, `0.2.4-rc1`) into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` when `candidate` is strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

/// Parses GitHub's `/releases/latest` JSON response and extracts the download URL for `asset_name`.
pub fn parse_github_release_json(raw: &str, asset_name: &str) -> CoreResult<Option<ReleaseInfo>> {
    let value: serde_json::Value = serde_json::from_str(raw).map_err(|e| {
        JumpError::ParseError(format!("không thể đọc JSON GitHub Release: {e}"))
    })?;

    if value.get("draft").and_then(|v| v.as_bool()).unwrap_or(false)
        || value
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
    {
        return Ok(None);
    }

    let Some(tag) = value.get("tag_name").and_then(|v| v.as_str()) else {
        return Ok(None);
    };
    let release_url = value
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or(GITHUB_RELEASES_PAGE)
        .to_string();

    let Some(assets) = value.get("assets").and_then(|v| v.as_array()) else {
        return Ok(None);
    };

    let mut asset_url: Option<String> = None;
    let mut sums_url: Option<String> = None;

    for item in assets {
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = item
            .get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if name == asset_name && !url.is_empty() {
            asset_url = Some(url.to_string());
        } else if name == SHA256SUMS_ASSET_NAME && !url.is_empty() {
            sums_url = Some(url.to_string());
        }
    }

    let Some(asset_download_url) = asset_url else {
        return Ok(None);
    };

    Ok(Some(ReleaseInfo {
        version: tag.trim().to_string(),
        release_url,
        asset_name: asset_name.to_string(),
        asset_download_url,
        sha256sums_url: sums_url,
    }))
}

/// Extracts the expected lowercase hex SHA-256 digest for `asset_name` from a `SHA256SUMS.txt` file.
pub fn find_expected_sha256(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        let basename = Path::new(file)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(file);
        if basename == asset_name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn sanitize_path_token(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if cleaned.is_empty() {
        "latest".to_string()
    } else {
        cleaned
    }
}

#[cfg(unix)]
fn shell_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(target_os = "windows")]
fn ps_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

#[cfg(unix)]
fn fetch_url_text(url: &str) -> CoreResult<String> {
    let path = build_augmented_path();
    let curl = resolve_executable("curl", &path);
    let output = ProcessCommand::new(&curl)
        .args([
            "-fsSL",
            "--connect-timeout",
            "6",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: JumpServer-Updater",
            url,
        ])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể gọi curl: {e}")))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(JumpError::ProcessError(format!(
            "không thể kiểm tra cập nhật từ GitHub ({err})"
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(target_os = "windows")]
fn fetch_url_text(url: &str) -> CoreResult<String> {
    let path = build_augmented_path();
    let ps = resolve_executable("powershell.exe", &path);
    let script = format!(
        "$ProgressPreference='SilentlyContinue'; \
         [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; \
         (Invoke-WebRequest -UseBasicParsing -TimeoutSec 15 \
           -Headers @{{'Accept'='application/vnd.github+json';'User-Agent'='JumpServer-Updater'}} \
           -Uri {u}).Content",
        u = ps_single_quote(url)
    );
    let output = ProcessCommand::new(&ps)
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể gọi PowerShell: {e}")))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(JumpError::ProcessError(format!(
            "không thể kiểm tra cập nhật từ GitHub ({err})"
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(unix)]
fn download_url_to_file(url: &str, dest: &Path) -> CoreResult<()> {
    let path = build_augmented_path();
    let curl = resolve_executable("curl", &path);
    let output = ProcessCommand::new(&curl)
        .args([
            "-fsSL",
            "--connect-timeout",
            "10",
            "--max-time",
            "180",
            "-H",
            "User-Agent: JumpServer-Updater",
            "-o",
            &dest.to_string_lossy(),
            url,
        ])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể tải bản cập nhật: {e}")))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(JumpError::ProcessError(format!(
            "tải bản cập nhật thất bại ({err})"
        )));
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn download_url_to_file(url: &str, dest: &Path) -> CoreResult<()> {
    let path = build_augmented_path();
    let ps = resolve_executable("powershell.exe", &path);
    let script = format!(
        "$ProgressPreference='SilentlyContinue'; \
         [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; \
         Invoke-WebRequest -UseBasicParsing -TimeoutSec 180 \
           -Headers @{{'User-Agent'='JumpServer-Updater'}} \
           -Uri {u} -OutFile {d}",
        u = ps_single_quote(url),
        d = ps_single_quote(&dest.to_string_lossy())
    );
    let output = ProcessCommand::new(&ps)
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể tải bản cập nhật: {e}")))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(JumpError::ProcessError(format!(
            "tải bản cập nhật thất bại ({err})"
        )));
    }
    Ok(())
}

fn compute_file_sha256(file: &Path) -> CoreResult<String> {
    let path = build_augmented_path();

    #[cfg(target_os = "macos")]
    let output = ProcessCommand::new(resolve_executable("shasum", &path))
        .args(["-a", "256"])
        .arg(file)
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể chạy shasum: {e}")))?;

    #[cfg(all(unix, not(target_os = "macos")))]
    let output = ProcessCommand::new(resolve_executable("sha256sum", &path))
        .arg(file)
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể chạy sha256sum: {e}")))?;

    #[cfg(target_os = "windows")]
    let output = ProcessCommand::new(resolve_executable("powershell.exe", &path))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!(
                "(Get-FileHash -Algorithm SHA256 -LiteralPath {}).Hash.ToLowerInvariant()",
                ps_single_quote(&file.to_string_lossy())
            ),
        ])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể tính SHA-256: {e}")))?;

    if !output.status.success() {
        return Err(JumpError::ProcessError(
            "không thể xác minh checksum SHA-256 của file cập nhật".to_string(),
        ));
    }

    let text = String::from_utf8_lossy(&output.stdout);
    let digest = text
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if digest.len() != 64 {
        return Err(JumpError::ProcessError(
            "định dạng SHA-256 trả về không hợp lệ".to_string(),
        ));
    }
    Ok(digest)
}

#[cfg(target_os = "macos")]
fn extract_and_locate_payload(archive: &Path, extract_dir: &Path) -> CoreResult<PathBuf> {
    let path = build_augmented_path();
    let ditto = resolve_executable("ditto", &path);
    let output = ProcessCommand::new(&ditto)
        .args([
            "-x",
            "-k",
            &archive.to_string_lossy(),
            &extract_dir.to_string_lossy(),
        ])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể giải nén bản cập nhật: {e}")))?;

    if !output.status.success() {
        return Err(JumpError::ProcessError(
            "giải nén file installer-macos-latest.zip thất bại".to_string(),
        ));
    }

    let candidates = [
        extract_dir
            .join("JumpServer-macOS-Installer")
            .join("JumpServer.app"),
        extract_dir.join("JumpServer.app"),
    ];
    for candidate in candidates {
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }

    Err(JumpError::ProcessError(
        "không tìm thấy JumpServer.app trong gói cập nhật tải về".to_string(),
    ))
}

/// Locates the directory containing `binary_name` inside `extract_dir` (checking both
/// `extract_dir` itself and any immediate subdirectory).
#[cfg(any(not(target_os = "macos"), test))]
fn locate_payload_dir(extract_dir: &Path, binary_name: &str) -> Option<PathBuf> {
    if extract_dir.join(binary_name).is_file() {
        return Some(extract_dir.to_path_buf());
    }
    if let Ok(entries) = fs::read_dir(extract_dir) {
        for entry in entries.flatten() {
            let candidate = entry.path();
            if candidate.is_dir() && candidate.join(binary_name).is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(all(unix, not(target_os = "macos")))]
fn extract_and_locate_payload(archive: &Path, extract_dir: &Path) -> CoreResult<PathBuf> {
    let path = build_augmented_path();
    let tar = resolve_executable("tar", &path);
    let output = ProcessCommand::new(&tar)
        .args([
            "-xzf",
            &archive.to_string_lossy(),
            "-C",
            &extract_dir.to_string_lossy(),
        ])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể giải nén bản cập nhật: {e}")))?;

    if !output.status.success() {
        return Err(JumpError::ProcessError(
            "giải nén file installer-ubuntu-latest.tar.gz thất bại".to_string(),
        ));
    }

    if let Some(dir) = locate_payload_dir(extract_dir, "jump-server") {
        return Ok(dir);
    }

    Err(JumpError::ProcessError(
        "không tìm thấy file thực thi jump-server trong gói cập nhật tải về".to_string(),
    ))
}

#[cfg(target_os = "windows")]
fn extract_and_locate_payload(archive: &Path, extract_dir: &Path) -> CoreResult<PathBuf> {
    let path = build_augmented_path();
    let ps = resolve_executable("powershell.exe", &path);
    let script = format!(
        "$ProgressPreference='SilentlyContinue'; \
         Expand-Archive -LiteralPath {a} -DestinationPath {d} -Force",
        a = ps_single_quote(&archive.to_string_lossy()),
        d = ps_single_quote(&extract_dir.to_string_lossy())
    );
    let output = ProcessCommand::new(&ps)
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .env("PATH", &path)
        .output()
        .map_err(|e| JumpError::ProcessError(format!("không thể giải nén bản cập nhật: {e}")))?;

    if !output.status.success() {
        return Err(JumpError::ProcessError(
            "giải nén file installer-windows-latest.zip thất bại".to_string(),
        ));
    }

    if let Some(dir) = locate_payload_dir(extract_dir, "jump-server.exe") {
        return Ok(dir);
    }

    Err(JumpError::ProcessError(
        "không tìm thấy jump-server.exe trong gói cập nhật tải về".to_string(),
    ))
}

#[cfg(target_os = "macos")]
fn resolve_macos_target_app() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors() {
            if ancestor
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("app"))
            {
                return ancestor.to_path_buf();
            }
        }
    }
    PathBuf::from("/Applications/JumpServer.app")
}

#[cfg(target_os = "macos")]
fn spawn_platform_installer(staged_app: &Path, stage_root: &Path) -> CoreResult<()> {
    use std::os::unix::fs::PermissionsExt;

    let dest_app = resolve_macos_target_app();
    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("jump-server-apply-update-{pid}.sh"));

    let script = format!(
        "#!/bin/sh\n\
         OLD_PID={pid}\n\
         SRC={src}\n\
         DEST={dest}\n\
         STAGE_ROOT={root}\n\
         i=0\n\
         while [ \"$i\" -lt 40 ]; do\n\
           if ! kill -0 \"$OLD_PID\" 2>/dev/null; then\n\
             break\n\
           fi\n\
           sleep 0.25\n\
           i=$((i + 1))\n\
         done\n\
         rm -rf \"$DEST\"\n\
         cp -R \"$SRC\" \"$DEST\"\n\
         xattr -dr com.apple.quarantine \"$DEST\" 2>/dev/null || true\n\
         if [ -w \"/usr/local/bin\" ]; then\n\
           ln -sf \"$DEST/Contents/MacOS/jump-server-cli\" /usr/local/bin/jump-server-cli 2>/dev/null || true\n\
         elif [ -w \"/opt/homebrew/bin\" ]; then\n\
           ln -sf \"$DEST/Contents/MacOS/jump-server-cli\" /opt/homebrew/bin/jump-server-cli 2>/dev/null || true\n\
         fi\n\
         open \"$DEST\"\n\
         rm -rf \"$STAGE_ROOT\" \"$0\"\n",
        src = shell_single_quote(&staged_app.to_string_lossy()),
        dest = shell_single_quote(&dest_app.to_string_lossy()),
        root = shell_single_quote(&stage_root.to_string_lossy()),
    );

    fs::write(&script_path, script.as_bytes()).map_err(|e| {
        JumpError::IoError(format!("không thể tạo script cài bản cập nhật: {e}"))
    })?;
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o700)).map_err(|e| {
        let _ = fs::remove_file(&script_path);
        JumpError::IoError(format!("không thể cấp quyền script cập nhật: {e}"))
    })?;

    ProcessCommand::new("/bin/sh")
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| JumpError::ProcessError(format!("không thể khởi chạy bộ cập nhật: {e}")))?;

    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn spawn_platform_installer(staged_dir: &Path, stage_root: &Path) -> CoreResult<()> {
    use std::os::unix::fs::PermissionsExt;

    let current_exe = std::env::current_exe().map_err(|e| {
        JumpError::IoError(format!("không xác định được đường dẫn ứng dụng hiện tại: {e}"))
    })?;
    let dest_dir = current_exe
        .parent()
        .ok_or_else(|| JumpError::IoError("thư mục chứa ứng dụng không hợp lệ".to_string()))?;

    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("jump-server-apply-update-{pid}.sh"));

    let script = format!(
        "#!/bin/sh\n\
         OLD_PID={pid}\n\
         SRC_DIR={src}\n\
         DEST_BIN={dest_bin}\n\
         DEST_DIR={dest_dir}\n\
         STAGE_ROOT={root}\n\
         i=0\n\
         while [ \"$i\" -lt 40 ]; do\n\
           if ! kill -0 \"$OLD_PID\" 2>/dev/null; then\n\
             break\n\
           fi\n\
           sleep 0.25\n\
           i=$((i + 1))\n\
         done\n\
         if [ -w \"$DEST_DIR\" ]; then\n\
           cp -f \"$SRC_DIR/jump-server\" \"$DEST_BIN\"\n\
           chmod +x \"$DEST_BIN\"\n\
           if [ -f \"$SRC_DIR/jump-server-cli\" ]; then\n\
             cp -f \"$SRC_DIR/jump-server-cli\" \"$DEST_DIR/jump-server-cli\"\n\
             chmod +x \"$DEST_DIR/jump-server-cli\"\n\
           fi\n\
         elif command -v pkexec >/dev/null 2>&1; then\n\
           pkexec /bin/sh -c 'cp -f \"$1/jump-server\" \"$2\" && chmod +x \"$2\" && if [ -f \"$1/jump-server-cli\" ]; then cp -f \"$1/jump-server-cli\" \"$3/jump-server-cli\" && chmod +x \"$3/jump-server-cli\"; fi' _ \"$SRC_DIR\" \"$DEST_BIN\" \"$DEST_DIR\"\n\
         fi\n\
         \"$DEST_BIN\" >/dev/null 2>&1 &\n\
         rm -rf \"$STAGE_ROOT\" \"$0\"\n",
        src = shell_single_quote(&staged_dir.to_string_lossy()),
        dest_bin = shell_single_quote(&current_exe.to_string_lossy()),
        dest_dir = shell_single_quote(&dest_dir.to_string_lossy()),
        root = shell_single_quote(&stage_root.to_string_lossy()),
    );

    fs::write(&script_path, script.as_bytes()).map_err(|e| {
        JumpError::IoError(format!("không thể tạo script cài bản cập nhật: {e}"))
    })?;
    fs::set_permissions(&script_path, fs::Permissions::from_mode(0o700)).map_err(|e| {
        let _ = fs::remove_file(&script_path);
        JumpError::IoError(format!("không thể cấp quyền script cập nhật: {e}"))
    })?;

    ProcessCommand::new("/bin/sh")
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| JumpError::ProcessError(format!("không thể khởi chạy bộ cập nhật: {e}")))?;

    Ok(())
}

#[cfg(target_os = "windows")]
fn spawn_platform_installer(staged_dir: &Path, stage_root: &Path) -> CoreResult<()> {
    let current_exe = std::env::current_exe().map_err(|e| {
        JumpError::IoError(format!("không xác định được đường dẫn ứng dụng hiện tại: {e}"))
    })?;
    let dest_dir = current_exe
        .parent()
        .ok_or_else(|| JumpError::IoError("thư mục chứa ứng dụng không hợp lệ".to_string()))?;

    let pid = std::process::id();
    let script_path = std::env::temp_dir().join(format!("jump-server-apply-update-{pid}.ps1"));

    let script = format!(
        "Wait-Process -Id {pid} -Timeout 15 -ErrorAction SilentlyContinue\r\n\
         Start-Sleep -Milliseconds 400\r\n\
         $srcDir = {src}\r\n\
         $destDir = {dest_dir}\r\n\
         $destBin = {dest_bin}\r\n\
         $stageRoot = {root}\r\n\
         Copy-Item -LiteralPath (Join-Path $srcDir 'jump-server.exe') -Destination $destBin -Force\r\n\
         $cliSrc = Join-Path $srcDir 'jump-server-cli.exe'\r\n\
         if (Test-Path -LiteralPath $cliSrc) {{\r\n\
           Copy-Item -LiteralPath $cliSrc -Destination (Join-Path $destDir 'jump-server-cli.exe') -Force\r\n\
         }}\r\n\
         Start-Process -FilePath $destBin\r\n\
         Remove-Item -LiteralPath $stageRoot -Recurse -Force -ErrorAction SilentlyContinue\r\n\
         Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue\r\n",
        src = ps_single_quote(&staged_dir.to_string_lossy()),
        dest_dir = ps_single_quote(&dest_dir.to_string_lossy()),
        dest_bin = ps_single_quote(&current_exe.to_string_lossy()),
        root = ps_single_quote(&stage_root.to_string_lossy()),
    );

    fs::write(&script_path, script.as_bytes()).map_err(|e| {
        JumpError::IoError(format!("không thể tạo script cài bản cập nhật: {e}"))
    })?;

    let path = build_augmented_path();
    let ps = resolve_executable("powershell.exe", &path);
    ProcessCommand::new(&ps)
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            &script_path.to_string_lossy(),
        ])
        .env("PATH", &path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| JumpError::ProcessError(format!("không thể khởi chạy bộ cập nhật: {e}")))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_versions_accurately() {
        assert_eq!(parse_semver("v0.2.4"), Some((0, 2, 4)));
        assert_eq!(parse_semver("0.2.10-beta.1"), Some((0, 2, 10)));
        assert_eq!(parse_semver("not-a-version"), None);

        assert!(is_newer_version("0.2.3", "v0.2.4"));
        assert!(is_newer_version("0.2.9", "v0.2.10"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("0.2.4", "v0.2.4"));
        assert!(!is_newer_version("0.2.5", "v0.2.4"));
    }

    #[test]
    fn parses_github_latest_release_and_sha256sums() {
        let json = r#"{
            "tag_name": "v0.2.4",
            "html_url": "https://github.com/LinhPhan9605/jump-server/releases/tag/v0.2.4",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "installer-macos-latest.zip",
                    "browser_download_url": "https://github.com/LinhPhan9605/jump-server/releases/download/v0.2.4/installer-macos-latest.zip"
                },
                {
                    "name": "SHA256SUMS.txt",
                    "browser_download_url": "https://github.com/LinhPhan9605/jump-server/releases/download/v0.2.4/SHA256SUMS.txt"
                }
            ]
        }"#;

        let info = parse_github_release_json(json, "installer-macos-latest.zip")
            .expect("parse json")
            .expect("release info");
        assert_eq!(info.version, "v0.2.4");
        assert!(info.asset_download_url.ends_with("installer-macos-latest.zip"));
        assert!(info.sha256sums_url.as_deref().is_some_and(|u| u.ends_with("SHA256SUMS.txt")));

        let sums = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  installer-macos-latest.zip\n\
                    aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  installer-ubuntu-latest.tar.gz\n";
        assert_eq!(
            find_expected_sha256(sums, "installer-macos-latest.zip").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(find_expected_sha256(sums, "missing.zip"), None);
    }

    #[test]
    fn locates_payload_dir_for_ubuntu_and_windows_archives() {
        let base = std::env::temp_dir().join(format!(
            "jump-updater-locate-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);

        let ubuntu_dir = base.join("ubuntu").join("jump-server-ubuntu");
        fs::create_dir_all(&ubuntu_dir).expect("create ubuntu dir");
        fs::write(ubuntu_dir.join("jump-server"), b"bin").expect("write bin");
        assert_eq!(
            locate_payload_dir(&base.join("ubuntu"), "jump-server"),
            Some(ubuntu_dir)
        );

        let win_dir = base.join("win").join("JumpServer-Windows");
        fs::create_dir_all(&win_dir).expect("create win dir");
        fs::write(win_dir.join("jump-server.exe"), b"bin").expect("write exe");
        assert_eq!(
            locate_payload_dir(&base.join("win"), "jump-server.exe"),
            Some(win_dir)
        );

        let _ = fs::remove_dir_all(&base);
    }
}
