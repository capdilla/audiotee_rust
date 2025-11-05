use crate::types::*;
use std::io::{BufRead, BufReader, Read};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioTeeError {
    #[error("AudioTee is already running")]
    AlreadyRunning,
    #[error("AudioTee is not running")]
    NotRunning,
    #[error("Unsupported platform: {0}")]
    UnsupportedPlatform(String),
    #[error("Spawn error: {0}")]
    Spawn(String),
    #[error("JSON parse error: {0}")]
    JsonParse(String),
}

pub struct AudioTee {
    options: AudioTeeOptions,
    child: Arc<Mutex<Option<Child>>>,
    is_running: Arc<Mutex<bool>>,
    stopped_emitted: Arc<AtomicBool>,
    on_data: Arc<Mutex<Option<DataCallback>>>,
    on_start: Arc<Mutex<Option<StartCallback>>>,
    on_stop: Arc<Mutex<Option<StopCallback>>>,
    on_error: Arc<Mutex<Option<ErrorCallback>>>,
    on_log: Arc<Mutex<Option<LogCallback>>>,
}

impl AudioTee {
    pub fn new(options: AudioTeeOptions) -> Self {
        Self {
            options,
            child: Arc::new(Mutex::new(None)),
            is_running: Arc::new(Mutex::new(false)),
            stopped_emitted: Arc::new(AtomicBool::new(false)),
            on_data: Arc::new(Mutex::new(None)),
            on_start: Arc::new(Mutex::new(None)),
            on_stop: Arc::new(Mutex::new(None)),
            on_error: Arc::new(Mutex::new(None)),
            on_log: Arc::new(Mutex::new(None)),
        }
    }

    pub fn on_data(self, cb: impl Fn(AudioChunk) + Send + Sync + 'static) -> Self {
        *self.on_data.lock().unwrap() = Some(Box::new(cb));
        self
    }
    pub fn on_start(self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        *self.on_start.lock().unwrap() = Some(Box::new(cb));
        self
    }
    pub fn on_stop(self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        *self.on_stop.lock().unwrap() = Some(Box::new(cb));
        self
    }
    pub fn on_error(
        self,
        cb: impl Fn(Box<dyn std::error::Error + Send + Sync>) + Send + Sync + 'static,
    ) -> Self {
        *self.on_error.lock().unwrap() = Some(Box::new(cb));
        self
    }
    pub fn on_log(self, cb: impl Fn(LogLevel, MessageData) + Send + Sync + 'static) -> Self {
        *self.on_log.lock().unwrap() = Some(Box::new(cb));
        self
    }

    fn build_arguments(&self) -> Vec<String> {
        let mut args = Vec::new();

        if let Some(sr) = self.options.sample_rate {
            args.push("--sample-rate".into());
            args.push(sr.to_string());
        }
        if let Some(cd) = self.options.chunk_duration_ms {
            args.push("--chunk-duration".into());
            args.push(format!("{}", cd as f64 / 1000.0));
        }
        if self.options.mute.unwrap_or(false) {
            args.push("--mute".into());
        }
        if let Some(include) = &self.options.include_processes {
            if !include.is_empty() {
                args.push("--include-processes".into());
                for p in include {
                    args.push(p.to_string());
                }
            }
        }
        if let Some(exclude) = &self.options.exclude_processes {
            if !exclude.is_empty() {
                args.push("--exclude-processes".into());
                for p in exclude {
                    args.push(p.to_string());
                }
            }
        }

        args
    }

    pub fn start(&mut self) -> Result<(), AudioTeeError> {
        {
            let running = self.is_running.lock().unwrap();
            if *running {
                return Err(AudioTeeError::AlreadyRunning);
            }
        }

        if cfg!(target_os = "macos") == false {
            return Err(AudioTeeError::UnsupportedPlatform(
                std::env::consts::OS.into(),
            ));
        }

        // Try to find the binary in multiple possible locations
        let binary_path = if let Ok(exe) = std::env::current_exe() {
            // Get the directory of the current executable
            if let Some(exe_dir) = exe.parent() {
                let candidate = exe_dir.join("audiotee");
                if candidate.exists() {
                    candidate.to_string_lossy().to_string()
                } else {
                    // Try various possible locations
                    let src_bin_path = std::path::PathBuf::from("src/bin/audiotee");
                    let debug_path = std::path::PathBuf::from("target/debug/audiotee");
                    let release_path = std::path::PathBuf::from("target/release/audiotee");

                    if src_bin_path.exists() {
                        src_bin_path.to_string_lossy().to_string()
                    } else if debug_path.exists() {
                        debug_path.to_string_lossy().to_string()
                    } else if release_path.exists() {
                        release_path.to_string_lossy().to_string()
                    } else {
                        // Fall back to just the binary name (assumes it's in PATH)
                        "audiotee".to_string()
                    }
                }
            } else {
                "audiotee".to_string()
            }
        } else {
            "audiotee".to_string()
        };

        let args = self.build_arguments();

        let mut cmd = Command::new(binary_path);
        cmd.args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| AudioTeeError::Spawn(e.to_string()))?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        *self.child.lock().unwrap() = Some(child);
        *self.is_running.lock().unwrap() = true;
        self.stopped_emitted.store(false, Ordering::SeqCst);

        // child exit watcher
        {
            let is_running_flag = Arc::clone(&self.is_running);
            let stopped_flag = Arc::clone(&self.stopped_emitted);
            let on_stop_cb = Arc::clone(&self.on_stop);
            let on_error_cb = Arc::clone(&self.on_error);
            let child_arc = Arc::clone(&self.child);
            thread::spawn(move || {
                loop {
                    // obtain lock and check child state
                    let mut child_opt = child_arc.lock().unwrap();
                    if let Some(child_ref) = child_opt.as_mut() {
                        match child_ref.try_wait() {
                            Ok(Some(status)) => {
                                // process exited
                                *child_opt = None; // drop child
                                *is_running_flag.lock().unwrap() = false;
                                if !status.success() {
                                    if let Some(cb) = &*on_error_cb.lock().unwrap() {
                                        cb(Box::new(AudioTeeError::Spawn(format!(
                                            "Process exited with status: {status}"
                                        ))));
                                    }
                                }
                                if !stopped_flag.swap(true, Ordering::SeqCst) {
                                    if let Some(cb) = &*on_stop_cb.lock().unwrap() {
                                        cb();
                                    }
                                }
                                break;
                            }
                            Ok(None) => {
                                // still running
                            }
                            Err(e) => {
                                if let Some(cb) = &*on_error_cb.lock().unwrap() {
                                    cb(Box::new(AudioTeeError::Spawn(e.to_string())));
                                }
                                break;
                            }
                        }
                    } else {
                        // child already cleared (stop called)
                        break;
                    }
                    thread::sleep(Duration::from_millis(200));
                }
            });
        }

        // stderr thread for logs
        if let Some(stderr) = stderr {
            let on_start = Arc::clone(&self.on_start);
            let on_stop = Arc::clone(&self.on_stop);
            let stopped_flag = Arc::clone(&self.stopped_emitted);
            let on_error = Arc::clone(&self.on_error);
            let on_log = Arc::clone(&self.on_log);
            let running_flag = Arc::clone(&self.is_running);
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line_res in reader.lines() {
                    match line_res {
                        Ok(line) => {
                            let trimmed = line.trim();
                            if trimmed.is_empty() {
                                continue;
                            }
                            match serde_json::from_str::<LogMessage>(trimmed) {
                                Ok(parsed) => {
                                    let data_val = parsed.data.clone().unwrap_or(MessageData {
                                        message: "(no message)".to_string(),
                                        context: None,
                                    });
                                    match parsed.message_type {
                                        MessageType::StreamStart => {
                                            if let Some(cb) = &*on_start.lock().unwrap() {
                                                cb();
                                            }
                                        }
                                        MessageType::StreamStop => {
                                            *running_flag.lock().unwrap() = false;
                                            if !stopped_flag.swap(true, Ordering::SeqCst) {
                                                if let Some(cb) = &*on_stop.lock().unwrap() {
                                                    cb();
                                                }
                                            }
                                        }
                                        MessageType::Error => {
                                            if let Some(cb) = &*on_error.lock().unwrap() {
                                                cb(Box::new(AudioTeeError::Spawn(
                                                    data_val.message.clone(),
                                                )));
                                            }
                                        }
                                        MessageType::Debug | MessageType::Info => {
                                            if let Some(cb) = &*on_log.lock().unwrap() {
                                                let level =
                                                    if parsed.message_type == MessageType::Debug {
                                                        LogLevel::Debug
                                                    } else {
                                                        LogLevel::Info
                                                    };
                                                cb(level, data_val.clone());
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                                Err(e) => {
                                    if let Some(cb) = &*on_error.lock().unwrap() {
                                        cb(Box::new(AudioTeeError::JsonParse(e.to_string())));
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            if let Some(cb) = &*on_error.lock().unwrap() {
                                cb(Box::new(AudioTeeError::JsonParse(e.to_string())));
                            }
                        }
                    }
                }
            });
        }

        // stdout thread for audio data
        if let Some(mut stdout) = stdout {
            let on_data = Arc::clone(&self.on_data);
            thread::spawn(move || {
                let mut buf = [0u8; 4096];
                loop {
                    match stdout.read(&mut buf) {
                        Ok(0) => break, // EOF
                        Ok(n) => {
                            let chunk = AudioChunk {
                                data: buf[..n].to_vec(),
                            };
                            if let Some(cb) = &*on_data.lock().unwrap() {
                                cb(chunk);
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
        }

        Ok(())
    }

    pub fn stop(&mut self) -> Result<(), AudioTeeError> {
        let mut child_opt = self.child.lock().unwrap();
        if child_opt.is_none() {
            return Err(AudioTeeError::NotRunning);
        }
        let child = child_opt.as_mut().unwrap();

        // send SIGTERM
        #[cfg(unix)]
        {
            use nix::sys::signal::{Signal, kill};
            use nix::unistd::Pid;
            if let Ok(_) = kill(Pid::from_raw(child.id() as i32), Signal::SIGTERM) {
                // wait some time then force kill
                thread::sleep(Duration::from_secs(5));
            }
        }
        let _ = child.kill();
        *child_opt = None;
        *self.is_running.lock().unwrap() = false;
        if !self.stopped_emitted.swap(true, Ordering::SeqCst) {
            if let Some(cb) = &*self.on_stop.lock().unwrap() {
                cb();
            }
        }
        Ok(())
    }

    pub fn is_active(&self) -> bool {
        *self.is_running.lock().unwrap()
    }
}
