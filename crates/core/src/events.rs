use serde::{Deserialize, Serialize};

/// Live runtime status of a port-forwarding tunnel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TunnelStatus {
    Stopped,
    Starting,
    Running {
        pid: u32,
        local_port: u16,
    },
    Error {
        message: String,
    },
}

impl TunnelStatus {
    pub const fn is_active(&self) -> bool {
        matches!(self, Self::Starting | Self::Running { .. })
    }

    pub fn label(&self) -> String {
        match self {
            Self::Stopped => "Đã dừng".to_string(),
            Self::Starting => "Đang kết nối...".to_string(),
            Self::Running { local_port, .. } => format!("Đang mở :{local_port}"),
            Self::Error { .. } => "Lỗi kết nối".to_string(),
        }
    }
}

/// Domain events emitted by `CommandDispatcher` and `TunnelManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkspaceEvent {
    ConnectionSaved {
        connection_id: String,
        name: String,
    },
    ConnectionDeleted {
        connection_id: String,
    },
    GroupCreated {
        group_id: String,
        name: String,
    },
    GroupDeleted {
        group_id: String,
    },
    TunnelStarted {
        connection_id: String,
        pid: u32,
        local_port: u16,
    },
    TunnelStopped {
        connection_id: String,
        reason: String,
    },
    TunnelLogLine {
        connection_id: String,
        line: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEnvelope {
    pub sequence: u64,
    pub event: WorkspaceEvent,
}
