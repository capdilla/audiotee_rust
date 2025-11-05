use audiotee::{AudioTee, AudioTeeOptions, AudioChunk, LogLevel, MessageData};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[test]
fn test_audiotee_creation() {
    let options = AudioTeeOptions {
        sample_rate: Some(44100),
        chunk_duration_ms: Some(100),
        mute: Some(true),
        include_processes: None,
        exclude_processes: None,
    };

    let tee = AudioTee::new(options.clone());
    assert!(!tee.is_active());
}

#[test]
fn test_audiotee_options_default() {
    let options = AudioTeeOptions::default();
    
    assert!(options.sample_rate.is_none());
    assert!(options.chunk_duration_ms.is_none());
    assert!(options.mute.is_none());
    assert!(options.include_processes.is_none());
    assert!(options.exclude_processes.is_none());
}

#[test]
fn test_audiotee_with_callbacks() {
    let data_received = Arc::new(Mutex::new(false));
    let start_called = Arc::new(Mutex::new(false));
    let error_called = Arc::new(Mutex::new(false));
    let log_called = Arc::new(Mutex::new(false));

    let data_flag = Arc::clone(&data_received);
    let start_flag = Arc::clone(&start_called);
    let error_flag = Arc::clone(&error_called);
    let log_flag = Arc::clone(&log_called);

    let options = AudioTeeOptions {
        sample_rate: Some(44100),
        chunk_duration_ms: Some(100),
        mute: Some(true),
        include_processes: None,
        exclude_processes: None,
    };

    let _tee = AudioTee::new(options)
        .on_data(move |_chunk: AudioChunk| {
            *data_flag.lock().unwrap() = true;
        })
        .on_start(move || {
            *start_flag.lock().unwrap() = true;
        })
        .on_error(move |_err| {
            *error_flag.lock().unwrap() = true;
        })
        .on_log(move |_level: LogLevel, _msg: MessageData| {
            *log_flag.lock().unwrap() = true;
        });

    // Verify callbacks are set up (they exist on the struct)
    // Note: We can't test if they're actually called without starting the process
    assert!(!_tee.is_active());
}

#[test]
fn test_audiotee_not_running_initially() {
    let options = AudioTeeOptions::default();
    let tee = AudioTee::new(options);
    
    assert!(!tee.is_active());
}

#[test]
fn test_stop_when_not_running() {
    let options = AudioTeeOptions::default();
    let mut tee = AudioTee::new(options);
    
    let result = tee.stop();
    assert!(result.is_err());
    
    if let Err(e) = result {
        assert_eq!(e.to_string(), "AudioTee is not running");
    }
}

#[test]
fn test_audiotee_options_with_processes() {
    let options = AudioTeeOptions {
        sample_rate: Some(48000),
        chunk_duration_ms: Some(200),
        mute: Some(false),
        include_processes: Some(vec![1234, 5678]),
        exclude_processes: Some(vec![9999]),
    };

    assert_eq!(options.sample_rate, Some(48000));
    assert_eq!(options.chunk_duration_ms, Some(200));
    assert_eq!(options.mute, Some(false));
    assert_eq!(options.include_processes, Some(vec![1234, 5678]));
    assert_eq!(options.exclude_processes, Some(vec![9999]));
}

#[test]
fn test_audio_chunk_creation() {
    let data = vec![0u8, 1, 2, 3, 4, 5];
    let chunk = AudioChunk {
        data: data.clone(),
    };
    
    assert_eq!(chunk.data, data);
    assert_eq!(chunk.data.len(), 6);
}

#[test]
#[cfg(target_os = "macos")]
fn test_start_returns_error_when_already_running() {
    // This test requires the audiotee binary to be built
    // It will fail if the binary is not found, which is expected behavior
    let options = AudioTeeOptions {
        sample_rate: Some(44100),
        chunk_duration_ms: Some(100),
        mute: Some(true),
        include_processes: None,
        exclude_processes: None,
    };

    let mut tee = AudioTee::new(options);
    
    // First start might fail if binary doesn't exist, that's ok for this test
    if tee.start().is_ok() {
        thread::sleep(Duration::from_millis(100));
        
        // Try to start again - should fail with AlreadyRunning
        let result = tee.start();
        assert!(result.is_err());
        
        if let Err(e) = result {
            assert_eq!(e.to_string(), "AudioTee is already running");
        }
        
        // Clean up
        let _ = tee.stop();
    }
}

#[test]
#[cfg(not(target_os = "macos"))]
fn test_start_fails_on_unsupported_platform() {
    let options = AudioTeeOptions::default();
    let mut tee = AudioTee::new(options);
    
    let result = tee.start();
    assert!(result.is_err());
    
    if let Err(e) = result {
        assert!(e.to_string().contains("Unsupported platform"));
    }
}

#[test]
fn test_multiple_audiotee_instances() {
    let options1 = AudioTeeOptions {
        sample_rate: Some(44100),
        ..Default::default()
    };
    
    let options2 = AudioTeeOptions {
        sample_rate: Some(48000),
        ..Default::default()
    };
    
    let tee1 = AudioTee::new(options1);
    let tee2 = AudioTee::new(options2);
    
    assert!(!tee1.is_active());
    assert!(!tee2.is_active());
}
