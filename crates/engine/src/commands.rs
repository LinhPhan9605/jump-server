use jump_core::{
    ConnectionGroup, ConnectionProfile, CoreResult, JumpError, JumpWorkspaceState, WorkspaceEvent,
};

use crate::Command;

/// Inserts a new connection or updates an existing connection by ID.
pub struct UpsertConnectionCommand {
    profile: ConnectionProfile,
    previous: Option<(usize, ConnectionProfile)>,
}

impl UpsertConnectionCommand {
    pub fn new(profile: ConnectionProfile) -> Self {
        Self {
            profile,
            previous: None,
        }
    }
}

impl Command for UpsertConnectionCommand {
    fn id(&self) -> &'static str {
        "connection::upsert"
    }

    fn execute(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        self.profile.validate()?;
        if let Some(idx) = state
            .connections
            .iter()
            .position(|c| c.id == self.profile.id)
        {
            let prev = state.connections[idx].clone();
            self.previous = Some((idx, prev));
            state.connections[idx] = self.profile.clone();
        } else {
            self.previous = None;
            state.connections.push(self.profile.clone());
        }
        state.selected_connection_id = Some(self.profile.id.clone());
        Ok(())
    }

    fn undo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        if let Some((idx, prev)) = self.previous.take() {
            if let Some(pos) = state
                .connections
                .iter()
                .position(|c| c.id == self.profile.id)
            {
                state.connections[pos] = prev;
            } else {
                let insert_at = idx.min(state.connections.len());
                state.connections.insert(insert_at, prev);
            }
        } else {
            state.connections.retain(|c| c.id != self.profile.id);
        }
        Ok(())
    }

    fn emitted_event(&self) -> Option<WorkspaceEvent> {
        Some(WorkspaceEvent::ConnectionSaved {
            connection_id: self.profile.id.clone(),
            name: self.profile.name.clone(),
        })
    }
}

/// Deletes a connection by ID and restores it at its original position on undo.
pub struct DeleteConnectionCommand {
    connection_id: String,
    removed: Option<(usize, ConnectionProfile)>,
}

impl DeleteConnectionCommand {
    pub fn new(connection_id: impl Into<String>) -> Self {
        Self {
            connection_id: connection_id.into(),
            removed: None,
        }
    }
}

impl Command for DeleteConnectionCommand {
    fn id(&self) -> &'static str {
        "connection::delete"
    }

    fn execute(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        let Some(idx) = state
            .connections
            .iter()
            .position(|c| c.id == self.connection_id)
        else {
            return Err(JumpError::NotFound(format!(
                "kết nối '{}'",
                self.connection_id
            )));
        };
        let removed = state.connections.remove(idx);
        self.removed = Some((idx, removed));
        if state.selected_connection_id.as_deref() == Some(&self.connection_id) {
            state.selected_connection_id = state.connections.first().map(|c| c.id.clone());
        }
        Ok(())
    }

    fn undo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        if let Some((idx, profile)) = self.removed.take() {
            let insert_at = idx.min(state.connections.len());
            state.selected_connection_id = Some(profile.id.clone());
            state.connections.insert(insert_at, profile);
        }
        Ok(())
    }

    fn emitted_event(&self) -> Option<WorkspaceEvent> {
        Some(WorkspaceEvent::ConnectionDeleted {
            connection_id: self.connection_id.clone(),
        })
    }
}

/// Duplicates an existing connection (appending ` copy`).
pub struct DuplicateConnectionCommand {
    source_id: String,
    created_id: Option<String>,
    created_name: Option<String>,
}

impl DuplicateConnectionCommand {
    pub fn new(source_id: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            created_id: None,
            created_name: None,
        }
    }

    pub fn created_id(&self) -> Option<&str> {
        self.created_id.as_deref()
    }
}

impl Command for DuplicateConnectionCommand {
    fn id(&self) -> &'static str {
        "connection::duplicate"
    }

    fn execute(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        let Some(idx) = state
            .connections
            .iter()
            .position(|c| c.id == self.source_id)
        else {
            return Err(JumpError::NotFound(format!("kết nối '{}'", self.source_id)));
        };

        let mut cloned = state.connections[idx].clone();
        let new_name = format!("{} copy", cloned.name);
        let new_id = state.next_connection_id(&new_name);
        cloned.id = new_id.clone();
        cloned.name = new_name.clone();

        state.connections.insert(idx + 1, cloned);
        state.selected_connection_id = Some(new_id.clone());
        self.created_id = Some(new_id);
        self.created_name = Some(new_name);
        Ok(())
    }

    fn undo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        if let Some(id) = self.created_id.take() {
            state.connections.retain(|c| c.id != id);
        }
        Ok(())
    }

    fn emitted_event(&self) -> Option<WorkspaceEvent> {
        match (&self.created_id, &self.created_name) {
            (Some(id), Some(name)) => Some(WorkspaceEvent::ConnectionSaved {
                connection_id: id.clone(),
                name: name.clone(),
            }),
            _ => None,
        }
    }
}

/// Creates a new folder / group.
pub struct CreateGroupCommand {
    name: String,
    created_id: Option<String>,
}

impl CreateGroupCommand {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            created_id: None,
        }
    }
}

impl Command for CreateGroupCommand {
    fn id(&self) -> &'static str {
        "group::create"
    }

    fn execute(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        let trimmed = self.name.trim();
        if trimmed.is_empty() {
            return Err(JumpError::InvalidInput(
                "Tên thư mục không được để trống".to_string(),
            ));
        }
        let id = state.next_group_id(trimmed);
        state.groups.push(ConnectionGroup {
            id: id.clone(),
            name: trimmed.to_string(),
            collapsed: false,
        });
        self.created_id = Some(id);
        Ok(())
    }

    fn undo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        if let Some(id) = self.created_id.take() {
            state.groups.retain(|g| g.id != id);
        }
        Ok(())
    }

    fn emitted_event(&self) -> Option<WorkspaceEvent> {
        self.created_id
            .as_ref()
            .map(|id| WorkspaceEvent::GroupCreated {
                group_id: id.clone(),
                name: self.name.trim().to_string(),
            })
    }
}

/// Deletes a folder / group and unassigns its member connections.
pub struct DeleteGroupCommand {
    group_id: String,
    removed_group: Option<(usize, ConnectionGroup)>,
    unassigned_connection_ids: Vec<String>,
}

impl DeleteGroupCommand {
    pub fn new(group_id: impl Into<String>) -> Self {
        Self {
            group_id: group_id.into(),
            removed_group: None,
            unassigned_connection_ids: Vec::new(),
        }
    }
}

impl Command for DeleteGroupCommand {
    fn id(&self) -> &'static str {
        "group::delete"
    }

    fn execute(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        let Some(idx) = state.groups.iter().position(|g| g.id == self.group_id) else {
            return Err(JumpError::NotFound(format!("thư mục '{}'", self.group_id)));
        };
        let group = state.groups.remove(idx);
        self.removed_group = Some((idx, group));
        self.unassigned_connection_ids.clear();

        for conn in &mut state.connections {
            if conn.group_id.as_deref() == Some(&self.group_id) {
                conn.group_id = None;
                self.unassigned_connection_ids.push(conn.id.clone());
            }
        }
        Ok(())
    }

    fn undo(&mut self, state: &mut JumpWorkspaceState) -> CoreResult<()> {
        if let Some((idx, group)) = self.removed_group.take() {
            let group_id = group.id.clone();
            let insert_at = idx.min(state.groups.len());
            state.groups.insert(insert_at, group);
            for conn in &mut state.connections {
                if self.unassigned_connection_ids.contains(&conn.id) {
                    conn.group_id = Some(group_id.clone());
                }
            }
        }
        Ok(())
    }

    fn emitted_event(&self) -> Option<WorkspaceEvent> {
        Some(WorkspaceEvent::GroupDeleted {
            group_id: self.group_id.clone(),
        })
    }
}
