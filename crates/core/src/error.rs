use std::error::Error;
use std::fmt;

/// Stable machine-readable error codes across CLI, Engine, and GUI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCode {
    InvalidInput,
    NotFound,
    ParseError,
    ProcessError,
    CommandFailed,
    IoError,
    PortUnavailable,
}

impl ErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "JUMP_E_INVALID_INPUT",
            Self::NotFound => "JUMP_E_NOT_FOUND",
            Self::ParseError => "JUMP_E_PARSE",
            Self::ProcessError => "JUMP_E_PROCESS",
            Self::CommandFailed => "JUMP_E_COMMAND",
            Self::IoError => "JUMP_E_IO",
            Self::PortUnavailable => "JUMP_E_PORT_UNAVAILABLE",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Unified error type across the JumpServer workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JumpError {
    InvalidInput(String),
    NotFound(String),
    ParseError(String),
    ProcessError(String),
    CommandFailed { command_id: String, reason: String },
    IoError(String),
    PortUnavailable { port: u16, reason: String },
}

impl JumpError {
    pub const fn code(&self) -> ErrorCode {
        match self {
            Self::InvalidInput(_) => ErrorCode::InvalidInput,
            Self::NotFound(_) => ErrorCode::NotFound,
            Self::ParseError(_) => ErrorCode::ParseError,
            Self::ProcessError(_) => ErrorCode::ProcessError,
            Self::CommandFailed { .. } => ErrorCode::CommandFailed,
            Self::IoError(_) => ErrorCode::IoError,
            Self::PortUnavailable { .. } => ErrorCode::PortUnavailable,
        }
    }

    pub fn user_message(&self) -> String {
        format!("[{}] {}", self.code(), self)
    }
}

impl fmt::Display for JumpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "Dữ liệu không hợp lệ: {msg}"),
            Self::NotFound(msg) => write!(f, "Không tìm thấy: {msg}"),
            Self::ParseError(msg) => write!(f, "Không thể phân tích lệnh: {msg}"),
            Self::ProcessError(msg) => write!(f, "Lỗi tiến trình tunnel: {msg}"),
            Self::CommandFailed { command_id, reason } => {
                write!(f, "Lệnh '{command_id}' thất bại: {reason}")
            }
            Self::IoError(msg) => write!(f, "Lỗi đọc/ghi tập tin: {msg}"),
            Self::PortUnavailable { port, reason } => {
                write!(f, "Cổng local {port} không khả dụng: {reason}")
            }
        }
    }
}

impl Error for JumpError {}

pub type CoreResult<T> = Result<T, JumpError>;
