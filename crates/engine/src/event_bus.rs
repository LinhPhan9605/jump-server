use std::collections::VecDeque;

use jump_core::{EventEnvelope, WorkspaceEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SubscriberId(u64);

type EventCallback = Box<dyn Fn(&EventEnvelope) + Send + Sync>;

/// In-process pub/sub event bus with bounded history (mirrors `velox-engine`).
pub struct EventBus {
    next_sequence: u64,
    next_subscriber: u64,
    subscribers: Vec<(SubscriberId, EventCallback)>,
    history: VecDeque<EventEnvelope>,
    max_history: usize,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(256)
    }
}

impl EventBus {
    pub fn new(max_history: usize) -> Self {
        Self {
            next_sequence: 1,
            next_subscriber: 1,
            subscribers: Vec::new(),
            history: VecDeque::new(),
            max_history: max_history.max(1),
        }
    }

    pub fn subscribe<F>(&mut self, callback: F) -> SubscriberId
    where
        F: Fn(&EventEnvelope) + Send + Sync + 'static,
    {
        let id = SubscriberId(self.next_subscriber);
        self.next_subscriber = self.next_subscriber.saturating_add(1);
        self.subscribers.push((id, Box::new(callback)));
        id
    }

    pub fn unsubscribe(&mut self, id: SubscriberId) -> bool {
        let before = self.subscribers.len();
        self.subscribers.retain(|(sub_id, _)| *sub_id != id);
        self.subscribers.len() != before
    }

    pub fn publish(&mut self, event: WorkspaceEvent) -> EventEnvelope {
        let envelope = EventEnvelope {
            sequence: self.next_sequence,
            event,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);

        if self.history.len() >= self.max_history {
            self.history.pop_front();
        }
        self.history.push_back(envelope.clone());

        for (_, cb) in &self.subscribers {
            cb(&envelope);
        }
        envelope
    }

    pub fn history(&self) -> &VecDeque<EventEnvelope> {
        &self.history
    }
}
