use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use jump_core::{CoreResult, JumpError, JumpWorkspaceState};
use serde::{Deserialize, Serialize};

use crate::crypto::{KEY_LEN, NONCE_LEN, TAG_LEN, decode_hex, encode_hex, fill_random, open, seal};

const VAULT_FORMAT: &str = "jump-server-vault";
const VAULT_VERSION: u32 = 1;
const VAULT_CIPHER: &str = "chacha20-poly1305";
const VAULT_AAD: &[u8] = b"jump-server-vault:v1:chacha20-poly1305";

#[cfg(target_os = "macos")]
const KEYCHAIN_SERVICE: &str = "com.jump-server.vault";
#[cfg(target_os = "macos")]
const KEYCHAIN_ACCOUNT: &str = "master-key";

/// Encrypted on-disk envelope storing the entire [`JumpWorkspaceState`]
/// (hosts, ports, usernames, passwords, keys, groups) encrypted via ChaCha20-Poly1305.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct EncryptedVaultEnvelope {
    format: String,
    version: u32,
    cipher: String,
    nonce_hex: String,
    ciphertext_hex: String,
    tag_hex: String,
}

/// Persists [`JumpWorkspaceState`] encrypted on disk using RFC 8439 ChaCha20-Poly1305
/// with atomic temp-file replacement and restricted `0600` file permissions.
///
/// Master key resolution order:
/// 1. `JUMP_SERVER_MASTER_KEY` environment variable (64-char hex, optional override)
/// 2. macOS Keychain (for default user config path), falling back cleanly to a `0600` key file
/// 3. Dedicated sibling `.key` file (`0600`) for custom config paths / Linux / Windows
#[derive(Debug, Clone)]
pub struct ConfigStore {
    path: PathBuf,
    #[cfg(target_os = "macos")]
    use_system_keychain: bool,
}

impl ConfigStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        #[cfg(target_os = "macos")]
        let use_system_keychain = path == Self::default_path();
        Self {
            path,
            #[cfg(target_os = "macos")]
            use_system_keychain,
        }
    }

    /// Resolves the default user config path:
    /// - `$JUMP_SERVER_CONFIG` if set
    /// - Windows: `%APPDATA%\jump-server\connections.json` (fallback `%USERPROFILE%\.config\jump-server\connections.json`)
    /// - macOS / Linux: `~/.config/jump-server/connections.json`
    pub fn default_path() -> PathBuf {
        if let Ok(custom) = env::var("JUMP_SERVER_CONFIG")
            && !custom.trim().is_empty()
        {
            return PathBuf::from(custom);
        }
        #[cfg(target_os = "windows")]
        {
            if let Ok(appdata) = env::var("APPDATA")
                && !appdata.trim().is_empty()
            {
                return PathBuf::from(appdata)
                    .join("jump-server")
                    .join("connections.json");
            }
            if let Ok(profile) = env::var("USERPROFILE")
                && !profile.trim().is_empty()
            {
                return PathBuf::from(profile)
                    .join(".config")
                    .join("jump-server")
                    .join("connections.json");
            }
        }
        if let Ok(home) = env::var("HOME")
            && !home.trim().is_empty()
        {
            return PathBuf::from(home)
                .join(".config")
                .join("jump-server")
                .join("connections.json");
        }
        PathBuf::from(".jump-server").join("connections.json")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Sibling keyfile path used when Keychain is disabled or unavailable.
    pub fn key_file_path(&self) -> PathBuf {
        let file_name = self
            .path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("connections.json");
        self.path.with_file_name(format!(".{file_name}.key"))
    }

    /// Loads encrypted state from disk; migrates any legacy plaintext file automatically;
    /// initializes sample demo state if the file does not exist yet.
    pub fn load_or_init_samples(&self) -> CoreResult<JumpWorkspaceState> {
        if !self.path.exists() {
            let state = JumpWorkspaceState::with_samples();
            self.save(&state)?;
            return Ok(state);
        }
        self.load()
    }

    /// Loads encrypted state from disk (auto-migrates legacy plaintext JSON to encrypted format).
    pub fn load(&self) -> CoreResult<JumpWorkspaceState> {
        let content = fs::read_to_string(&self.path).map_err(|e| {
            JumpError::IoError(format!("không thể đọc {}: {e}", self.path.display()))
        })?;

        // 1. Standard path: encrypted vault envelope
        if let Ok(envelope) = serde_json::from_str::<EncryptedVaultEnvelope>(&content)
            && envelope.format == VAULT_FORMAT
        {
            let key = self.load_or_create_master_key()?;
            let plaintext = decrypt_envelope(&envelope, &key)?;
            let state = serde_json::from_slice::<JumpWorkspaceState>(&plaintext).map_err(|e| {
                JumpError::InvalidInput(format!("dữ liệu sau giải mã không hợp lệ: {e}"))
            })?;
            return Ok(state);
        }

        // 2. Seamless migration: if a legacy plaintext JSON exists, load it and immediately
        // re-save as encrypted vault so plaintext is replaced on disk.
        let state = serde_json::from_str::<JumpWorkspaceState>(&content).map_err(|e| {
            JumpError::InvalidInput(format!(
                "tập tin cấu hình {} sai định dạng hoặc không thể giải mã: {e}",
                self.path.display()
            ))
        })?;
        self.save(&state)?;
        Ok(state)
    }

    /// Encrypts `state` with a fresh random 96-bit nonce and atomically writes it to disk.
    pub fn save(&self, state: &JumpWorkspaceState) -> CoreResult<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| {
                JumpError::IoError(format!("không thể tạo thư mục {}: {e}", parent.display()))
            })?;
        }

        let key = self.load_or_create_master_key()?;
        let plaintext = serde_json::to_vec(state)
            .map_err(|e| JumpError::IoError(format!("không thể serialize cấu hình: {e}")))?;

        let mut nonce = [0u8; NONCE_LEN];
        fill_random(&mut nonce)?;
        let (ciphertext, tag) = seal(&key, &nonce, VAULT_AAD, &plaintext);

        let envelope = EncryptedVaultEnvelope {
            format: VAULT_FORMAT.to_string(),
            version: VAULT_VERSION,
            cipher: VAULT_CIPHER.to_string(),
            nonce_hex: encode_hex(&nonce),
            ciphertext_hex: encode_hex(&ciphertext),
            tag_hex: encode_hex(&tag),
        };

        let json = serde_json::to_string_pretty(&envelope)
            .map_err(|e| JumpError::IoError(format!("không thể serialize vault JSON: {e}")))?;

        let tmp_path = self.path.with_extension("json.tmp");
        fs::write(&tmp_path, json.as_bytes()).map_err(|e| {
            JumpError::IoError(format!("không thể ghi file tạm {}: {e}", tmp_path.display()))
        })?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = fs::Permissions::from_mode(0o600);
            let _ = fs::set_permissions(&tmp_path, perms);
        }

        fs::rename(&tmp_path, &self.path).map_err(|e| {
            JumpError::IoError(format!(
                "không thể lưu cấu hình mã hóa vào {}: {e}",
                self.path.display()
            ))
        })?;
        Ok(())
    }

    /// Exports pretty JSON with passwords redacted so clipboard exports never leak raw secrets.
    pub fn export_pretty_json(state: &JumpWorkspaceState) -> CoreResult<String> {
        let mut sanitized = state.clone();
        for conn in &mut sanitized.connections {
            if !conn.ssh.jump_host.password.is_empty() {
                conn.ssh.jump_host.password = "********".to_string();
            }
            if !conn.ssh.jump_host_2.password.is_empty() {
                conn.ssh.jump_host_2.password = "********".to_string();
            }
            if !conn.ssh.target_password.is_empty() {
                conn.ssh.target_password = "********".to_string();
            }
            if !conn.terminal.password.is_empty() {
                conn.terminal.password = "********".to_string();
            }
            if !conn.terminal.jump_host.password.is_empty() {
                conn.terminal.jump_host.password = "********".to_string();
            }
            if !conn.terminal.jump_host_2.password.is_empty() {
                conn.terminal.jump_host_2.password = "********".to_string();
            }
        }
        serde_json::to_string_pretty(&sanitized)
            .map_err(|e| JumpError::IoError(format!("không thể xuất JSON: {e}")))
    }

    pub fn import_from_json(raw: &str) -> CoreResult<JumpWorkspaceState> {
        serde_json::from_str::<JumpWorkspaceState>(raw)
            .map_err(|e| JumpError::InvalidInput(format!("JSON import không hợp lệ: {e}")))
    }

    fn load_or_create_master_key(&self) -> CoreResult<[u8; KEY_LEN]> {
        // 1. Optional explicit env var override
        if let Ok(env_hex) = env::var("JUMP_SERVER_MASTER_KEY")
            && !env_hex.trim().is_empty()
        {
            return parse_key_hex(&env_hex);
        }

        // 2. macOS Keychain for default user vault
        #[cfg(target_os = "macos")]
        if self.use_system_keychain
            && let Some(key) = read_macos_keychain_key()
        {
            return Ok(key);
        }

        // 3. Dedicated sibling 0600 keyfile
        let key_path = self.key_file_path();
        if key_path.exists() {
            let raw = fs::read_to_string(&key_path).map_err(|e| {
                JumpError::IoError(format!("không thể đọc khóa {}: {e}", key_path.display()))
            })?;
            return parse_key_hex(&raw);
        }

        // Generate a brand-new 256-bit master key from OS CSPRNG
        let mut new_key = [0u8; KEY_LEN];
        fill_random(&mut new_key)?;
        let hex = encode_hex(&new_key);

        #[cfg(target_os = "macos")]
        if self.use_system_keychain && write_macos_keychain_key(&hex) {
            return Ok(new_key);
        }

        if let Some(parent) = key_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| {
                JumpError::IoError(format!("không thể tạo thư mục {}: {e}", parent.display()))
            })?;
        }
        fs::write(&key_path, hex.as_bytes()).map_err(|e| {
            JumpError::IoError(format!("không thể ghi khóa {}: {e}", key_path.display()))
        })?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
        }

        Ok(new_key)
    }
}

fn decrypt_envelope(envelope: &EncryptedVaultEnvelope, key: &[u8; KEY_LEN]) -> CoreResult<Vec<u8>> {
    if envelope.version != VAULT_VERSION || envelope.cipher != VAULT_CIPHER {
        return Err(JumpError::InvalidInput(format!(
            "phiên bản vault không được hỗ trợ (v{}, {})",
            envelope.version, envelope.cipher
        )));
    }
    let nonce_vec = decode_hex(&envelope.nonce_hex)?;
    if nonce_vec.len() != NONCE_LEN {
        return Err(JumpError::InvalidInput("nonce không đủ 12 byte".to_string()));
    }
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(&nonce_vec);

    let tag_vec = decode_hex(&envelope.tag_hex)?;
    if tag_vec.len() != TAG_LEN {
        return Err(JumpError::InvalidInput("tag xác thực không đủ 16 byte".to_string()));
    }
    let mut tag = [0u8; TAG_LEN];
    tag.copy_from_slice(&tag_vec);

    let ciphertext = decode_hex(&envelope.ciphertext_hex)?;
    open(key, &nonce, VAULT_AAD, &ciphertext, &tag)
}

fn parse_key_hex(raw: &str) -> CoreResult<[u8; KEY_LEN]> {
    let bytes = decode_hex(raw)?;
    if bytes.len() != KEY_LEN {
        return Err(JumpError::InvalidInput(format!(
            "khóa mã hóa phải dài 32 byte (64 ký tự hex), nhận {} byte",
            bytes.len()
        )));
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&bytes);
    Ok(key)
}

#[cfg(target_os = "macos")]
fn read_macos_keychain_key() -> Option<[u8; KEY_LEN]> {
    let output = std::process::Command::new("security")
        .args([
            "find-generic-password",
            "-s",
            KEYCHAIN_SERVICE,
            "-a",
            KEYCHAIN_ACCOUNT,
            "-w",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let hex = String::from_utf8_lossy(&output.stdout);
    parse_key_hex(&hex).ok()
}

#[cfg(target_os = "macos")]
fn write_macos_keychain_key(hex_key: &str) -> bool {
    std::process::Command::new("security")
        .args([
            "add-generic-password",
            "-U",
            "-s",
            KEYCHAIN_SERVICE,
            "-a",
            KEYCHAIN_ACCOUNT,
            "-w",
            hex_key,
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}
