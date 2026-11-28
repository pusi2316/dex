use crate::brain::claude_api::Message;
use std::sync::Mutex;
use tauri::State;

pub struct ConversationState {
    messages: Mutex<Vec<Message>>,
}

impl ConversationState {
    pub fn new() -> Self {
        ConversationState {
            messages: Mutex::new(Vec::new()),
        }
    }

    pub fn push(&self, message: Message) {
        self.lock().push(message);
    }

    pub fn snapshot(&self) -> Vec<Message> {
        self.lock().clone()
    }

    pub fn clear(&self) {
        self.lock().clear();
    }

    // A poisoned lock only means another thread panicked mid-push or mid-clone,
    // which can't leave the Vec half-written, so recover instead of failing the turn.
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Message>> {
        self.messages.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[tauri::command]
pub fn reset_conversation(conversation: State<ConversationState>) {
    conversation.clear();
}

#[cfg(test)]
mod tests {
    use super::ConversationState;
    use crate::brain::claude_api::Message;

    #[test]
    fn snapshot_returns_messages_in_push_order() {
        let state = ConversationState::new();
        state.push(Message::user("hi"));
        state.push(Message::assistant("hello"));

        let history = state.snapshot();
        assert_eq!(history.len(), 2);
        assert_eq!((history[0].role.as_str(), history[0].content.as_str()), ("user", "hi"));
        assert_eq!(
            (history[1].role.as_str(), history[1].content.as_str()),
            ("assistant", "hello")
        );
    }

    #[test]
    fn clear_empties_the_history() {
        let state = ConversationState::new();
        state.push(Message::user("hi"));
        state.clear();
        assert!(state.snapshot().is_empty());
    }

    #[test]
    fn snapshot_is_an_independent_copy() {
        let state = ConversationState::new();
        state.push(Message::user("first"));

        let before = state.snapshot();
        state.push(Message::assistant("second"));

        assert_eq!(before.len(), 1);
        assert_eq!(state.snapshot().len(), 2);
    }
}
