use audiotee::{LogLevel, LogMessage, MessageData, MessageType};

#[test]
fn test_message_type_serialization() {
    let metadata = MessageType::Metadata;
    let json = serde_json::to_string(&metadata).unwrap();
    assert_eq!(json, "\"metadata\"");
    
    let stream_start = MessageType::StreamStart;
    let json = serde_json::to_string(&stream_start).unwrap();
    assert_eq!(json, "\"stream_start\"");
    
    let error = MessageType::Error;
    let json = serde_json::to_string(&error).unwrap();
    assert_eq!(json, "\"error\"");
}

#[test]
fn test_message_type_deserialization() {
    let json = "\"metadata\"";
    let msg_type: MessageType = serde_json::from_str(json).unwrap();
    assert_eq!(msg_type, MessageType::Metadata);
    
    let json = "\"stream_start\"";
    let msg_type: MessageType = serde_json::from_str(json).unwrap();
    assert_eq!(msg_type, MessageType::StreamStart);
    
    let json = "\"info\"";
    let msg_type: MessageType = serde_json::from_str(json).unwrap();
    assert_eq!(msg_type, MessageType::Info);
}

#[test]
fn test_log_level_serialization() {
    let info = LogLevel::Info;
    let json = serde_json::to_string(&info).unwrap();
    assert_eq!(json, "\"info\"");
    
    let debug = LogLevel::Debug;
    let json = serde_json::to_string(&debug).unwrap();
    assert_eq!(json, "\"debug\"");
}

#[test]
fn test_message_data_serialization() {
    let data = MessageData {
        message: "Test message".to_string(),
        context: None,
    };
    
    let json = serde_json::to_string(&data).unwrap();
    assert!(json.contains("Test message"));
    
    // With context
    let data_with_context = MessageData {
        message: "Test with context".to_string(),
        context: Some(serde_json::json!({"key": "value"})),
    };
    
    let json = serde_json::to_string(&data_with_context).unwrap();
    assert!(json.contains("Test with context"));
    assert!(json.contains("context"));
}

#[test]
fn test_message_data_deserialization() {
    let json = r#"{"message":"Hello","context":null}"#;
    let data: MessageData = serde_json::from_str(json).unwrap();
    assert_eq!(data.message, "Hello");
    assert!(data.context.is_none());
    
    let json_with_context = r#"{"message":"World","context":{"foo":"bar"}}"#;
    let data: MessageData = serde_json::from_str(json_with_context).unwrap();
    assert_eq!(data.message, "World");
    assert!(data.context.is_some());
}

#[test]
fn test_log_message_full_serialization() {
    let log_msg = LogMessage {
        timestamp: "2025-11-05T10:00:00Z".to_string(),
        message_type: MessageType::Info,
        data: Some(MessageData {
            message: "Audio stream started".to_string(),
            context: Some(serde_json::json!({"sample_rate": 44100})),
        }),
    };
    
    let json = serde_json::to_string(&log_msg).unwrap();
    assert!(json.contains("2025-11-05T10:00:00Z"));
    assert!(json.contains("info"));
    assert!(json.contains("Audio stream started"));
    assert!(json.contains("sample_rate"));
}

#[test]
fn test_log_message_deserialization() {
    let json = r#"{
        "timestamp": "2025-11-05T10:00:00Z",
        "message_type": "stream_start",
        "data": {
            "message": "Stream starting",
            "context": null
        }
    }"#;
    
    let log_msg: LogMessage = serde_json::from_str(json).unwrap();
    assert_eq!(log_msg.timestamp, "2025-11-05T10:00:00Z");
    assert_eq!(log_msg.message_type, MessageType::StreamStart);
    assert!(log_msg.data.is_some());
    
    if let Some(data) = log_msg.data {
        assert_eq!(data.message, "Stream starting");
        assert!(data.context.is_none());
    }
}

#[test]
fn test_log_message_without_data() {
    let json = r#"{
        "timestamp": "2025-11-05T10:00:00Z",
        "message_type": "stream_stop"
    }"#;
    
    let log_msg: LogMessage = serde_json::from_str(json).unwrap();
    assert_eq!(log_msg.timestamp, "2025-11-05T10:00:00Z");
    assert_eq!(log_msg.message_type, MessageType::StreamStop);
    assert!(log_msg.data.is_none());
}

#[test]
fn test_all_message_types() {
    let types = vec![
        MessageType::Metadata,
        MessageType::StreamStart,
        MessageType::StreamStop,
        MessageType::Info,
        MessageType::Error,
        MessageType::Debug,
    ];
    
    for msg_type in types {
        let serialized = serde_json::to_string(&msg_type).unwrap();
        let deserialized: MessageType = serde_json::from_str(&serialized).unwrap();
        assert_eq!(msg_type, deserialized);
    }
}

#[test]
fn test_log_levels() {
    let levels = vec![LogLevel::Info, LogLevel::Debug];
    
    for level in levels {
        let serialized = serde_json::to_string(&level).unwrap();
        let deserialized: LogLevel = serde_json::from_str(&serialized).unwrap();
        assert_eq!(level, deserialized);
    }
}
