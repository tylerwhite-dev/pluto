use pluto_core::{Command, TimerState};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Request {
    Hello,
    Command { id: u64, command: Command },
    Detach { id: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Response {
    State(TimerState),
    Detached { id: u64 },
    Rejected { id: u64, message: String },
    Unavailable { message: String },
    Fatal { message: String },
}
