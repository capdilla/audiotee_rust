use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct AudioTeeOptions {
    pub sample_rate: Option<u32>,
    pub chunk_duration_ms: Option<u64>,
    pub mute: Option<bool>,
    pub include_processes: Option<Vec<u32>>,
    pub exclude_processes: Option<Vec<u32>>,
}

#[derive(Debug, Clone)]
pub struct AudioChunk {
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MessageType {
    Metadata,
    StreamStart,
    StreamStop,
    Info,
    Error,
    Debug,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LogLevel {
    Info,
    Debug,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageData {
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogMessage {
    pub timestamp: String,
    pub message_type: MessageType,
    #[serde(default)]
    pub data: Option<MessageData>,
}

pub type DataCallback = Box<dyn Fn(AudioChunk) + Send + Sync>;
pub type StartCallback = Box<dyn Fn() + Send + Sync>;
pub type StopCallback = Box<dyn Fn() + Send + Sync>;
pub type ErrorCallback = Box<dyn Fn(Box<dyn std::error::Error + Send + Sync>) + Send + Sync>;
pub type LogCallback = Box<dyn Fn(LogLevel, MessageData) + Send + Sync>;
