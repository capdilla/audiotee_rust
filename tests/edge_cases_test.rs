use audiotee::{AudioTee, AudioTeeOptions};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::thread;

#[test]
fn test_options_cloning() {
    let original = AudioTeeOptions {
        sample_rate: Some(44100),
        chunk_duration_ms: Some(100),
        mute: Some(true),
        include_processes: Some(vec![123, 456]),
        exclude_processes: Some(vec![789]),
    };
    
    let cloned = original.clone();
    
    assert_eq!(original.sample_rate, cloned.sample_rate);
    assert_eq!(original.chunk_duration_ms, cloned.chunk_duration_ms);
    assert_eq!(original.mute, cloned.mute);
    assert_eq!(original.include_processes, cloned.include_processes);
    assert_eq!(original.exclude_processes, cloned.exclude_processes);
}

#[test]
fn test_sequential_stop_calls() {
    let options = AudioTeeOptions::default();
    let mut tee = AudioTee::new(options);
    
    // First stop should fail (not running)
    let result1 = tee.stop();
    assert!(result1.is_err());
    
    // Second stop should also fail (still not running)
    let result2 = tee.stop();
    assert!(result2.is_err());
}

#[test]
fn test_callback_chain() {
    let counter = Arc::new(Mutex::new(0));
    
    let c1 = Arc::clone(&counter);
    let c2 = Arc::clone(&counter);
    let c3 = Arc::clone(&counter);
    
    let options = AudioTeeOptions::default();
    
    let _tee = AudioTee::new(options)
        .on_start(move || {
            *c1.lock().unwrap() += 1;
        })
        .on_stop(move || {
            *c2.lock().unwrap() += 10;
        })
        .on_error(move |_| {
            *c3.lock().unwrap() += 100;
        });
    
    // Counter should still be 0 since callbacks haven't been triggered
    assert_eq!(*counter.lock().unwrap(), 0);
}

#[test]
fn test_empty_process_lists() {
    let options = AudioTeeOptions {
        sample_rate: Some(48000),
        chunk_duration_ms: None,
        mute: Some(false),
        include_processes: Some(vec![]),
        exclude_processes: Some(vec![]),
    };
    
    let tee = AudioTee::new(options);
    assert!(!tee.is_active());
}

#[test]
fn test_high_sample_rate() {
    let options = AudioTeeOptions {
        sample_rate: Some(192000),
        chunk_duration_ms: Some(50),
        mute: Some(true),
        include_processes: None,
        exclude_processes: None,
    };
    
    let tee = AudioTee::new(options.clone());
    assert!(!tee.is_active());
    assert_eq!(options.sample_rate, Some(192000));
}

#[test]
fn test_low_chunk_duration() {
    let options = AudioTeeOptions {
        sample_rate: Some(44100),
        chunk_duration_ms: Some(10),
        mute: Some(true),
        include_processes: None,
        exclude_processes: None,
    };
    
    let tee = AudioTee::new(options.clone());
    assert!(!tee.is_active());
    assert_eq!(options.chunk_duration_ms, Some(10));
}

#[test]
fn test_long_chunk_duration() {
    let options = AudioTeeOptions {
        sample_rate: Some(44100),
        chunk_duration_ms: Some(5000),
        mute: Some(false),
        include_processes: None,
        exclude_processes: None,
    };
    
    let tee = AudioTee::new(options.clone());
    assert!(!tee.is_active());
    assert_eq!(options.chunk_duration_ms, Some(5000));
}

#[test]
fn test_mute_variations() {
    let muted = AudioTeeOptions {
        mute: Some(true),
        ..Default::default()
    };
    
    let unmuted = AudioTeeOptions {
        mute: Some(false),
        ..Default::default()
    };
    
    let default = AudioTeeOptions {
        mute: None,
        ..Default::default()
    };
    
    assert_eq!(muted.mute, Some(true));
    assert_eq!(unmuted.mute, Some(false));
    assert_eq!(default.mute, None);
}

#[test]
fn test_large_process_list() {
    let large_list: Vec<u32> = (1..1000).collect();
    
    let options = AudioTeeOptions {
        sample_rate: Some(44100),
        chunk_duration_ms: Some(100),
        mute: Some(true),
        include_processes: Some(large_list.clone()),
        exclude_processes: None,
    };
    
    assert_eq!(options.include_processes.as_ref().unwrap().len(), 999);
    assert_eq!(options.include_processes.as_ref().unwrap()[0], 1);
    assert_eq!(options.include_processes.as_ref().unwrap()[998], 999);
}

#[test]
fn test_concurrent_audiotee_creation() {
    let handles: Vec<_> = (0..10)
        .map(|i| {
            thread::spawn(move || {
                let options = AudioTeeOptions {
                    sample_rate: Some(44100 + i * 100),
                    ..Default::default()
                };
                let tee = AudioTee::new(options);
                assert!(!tee.is_active());
            })
        })
        .collect();
    
    for handle in handles {
        handle.join().unwrap();
    }
}

#[test]
fn test_is_active_consistency() {
    let options = AudioTeeOptions::default();
    let tee = AudioTee::new(options);
    
    // Check multiple times
    for _ in 0..10 {
        assert!(!tee.is_active());
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn test_options_partial_configuration() {
    // Test various partial configurations
    let configs = vec![
        AudioTeeOptions {
            sample_rate: Some(44100),
            ..Default::default()
        },
        AudioTeeOptions {
            chunk_duration_ms: Some(100),
            ..Default::default()
        },
        AudioTeeOptions {
            mute: Some(true),
            ..Default::default()
        },
        AudioTeeOptions {
            include_processes: Some(vec![123]),
            ..Default::default()
        },
        AudioTeeOptions {
            exclude_processes: Some(vec![456]),
            ..Default::default()
        },
    ];
    
    for config in configs {
        let tee = AudioTee::new(config);
        assert!(!tee.is_active());
    }
}
