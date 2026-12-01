//! Worker Node Supervisor
//!
//! Manages the lifecycle of the local RPC worker instance (ggml-rpc-server),
//! monitors local memory allocation, CPU/GPU utilization, and reports telemetry.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use sysinfo::{MemoryRefreshKind, RefreshKind, System};
use tokio::process::{Child, Command};
use tokio::sync::RwLock;
use tracing::info;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkerStatus {
    pub state: String, // "starting", "running", "stopped", "error"
    pub peer: Option<String>,
    pub held_mb: u64,
    pub free_ram_mb: u64,
    pub total_ram_mb: u64,
    pub bandwidth_gbps: f64,
    pub port: u16,
    pub backend: String,
    pub last_error: Option<String>,
}

pub struct WorkerSupervisor {
    port: u16,
    threads: usize,
    backend: String,
    executable: Option<PathBuf>,
    cache_dir: PathBuf,
    status: Arc<RwLock<WorkerStatus>>,
    running: Arc<AtomicBool>,
    child_process: Arc<tokio::sync::Mutex<Option<Child>>>,
}

impl WorkerSupervisor {
    pub fn new(port: u16, threads: usize, backend: String, cache_dir: PathBuf, executable: Option<PathBuf>) -> Self {
        let (total_ram, free_ram) = Self::query_ram();
        let status = WorkerStatus {
            state: "stopped".to_string(),
            peer: None,
            held_mb: 0,
            free_ram_mb: free_ram,
            total_ram_mb: total_ram,
            bandwidth_gbps: 0.0,
            port,
            backend: backend.clone(),
            last_error: None,
        };

        Self {
            port,
            threads,
            backend,
            executable,
            cache_dir,
            status: Arc::new(RwLock::new(status)),
            running: Arc::new(AtomicBool::new(false)),
            child_process: Arc::new(tokio::sync::Mutex::new(None)),
        }
    }

    /// Queries system RAM in megabytes.
    pub fn query_ram() -> (u64, u64) {
        let mut sys = System::new_with_specifics(
            RefreshKind::new().with_memory(MemoryRefreshKind::everything()),
        );
        sys.refresh_memory();
        let total_mb = sys.total_memory() / (1024 * 1024);
        let free_mb = sys.available_memory() / (1024 * 1024);
        (total_mb, free_mb)
    }

    /// Starts the worker service.
    /// Finds or invokes `rpc-server` / `ggml-rpc-server` or the embedded native library.
    pub async fn start(&self, bandwidth_gbps: f64) -> Result<()> {
        if self.running.load(Ordering::SeqCst) {
            return Ok(());
        }

        std::fs::create_dir_all(&self.cache_dir).context("Failed to create worker cache directory")?;

        let (_, free_ram) = Self::query_ram();
        {
            let mut s = self.status.write().await;
            s.state = "starting".to_string();
            s.free_ram_mb = free_ram;
            s.bandwidth_gbps = bandwidth_gbps;
        }

        info!(
            port = self.port,
            threads = self.threads,
            backend = %self.backend,
            free_ram_mb = free_ram,
            "Launching RPC worker node"
        );

        let bin = self.executable.clone().or_else(|| {
            ["rpc-server", "rpc-server.exe", "ggml-rpc-server", "ggml-rpc-server.exe"]
                .iter()
                .find_map(|name| which::which(name).ok())
        }).or_else(|| {
            ["./bin/rpc-server", "./bin/rpc-server.exe", "../build/bin/rpc-server", "../build/bin/rpc-server.exe"]
                .iter().map(PathBuf::from).find(|p| p.is_file())
        });
        let bin = match bin {
            Some(path) => path,
            None => {
                let message = "ggml RPC server executable not found. Install rpc-server or pass --rpc-server <path>; worker was not started.";
                let mut s = self.status.write().await;
                s.state = "error".to_string();
                s.last_error = Some(message.to_string());
                anyhow::bail!(message);
            }
        };

        info!(path = ?bin, "Starting ggml RPC worker process");
        let mut child = Command::new(&bin);
        child.arg("--host").arg("0.0.0.0")
            .arg("--port").arg(self.port.to_string())
            .arg("--threads").arg(self.threads.to_string())
            .arg("--cache")
            .env("LLAMA_CACHE", &self.cache_dir)
            .stdout(Stdio::null()).stderr(Stdio::null());
        let child = match child.spawn() {
            Ok(child) => child,
            Err(error) => {
                let message = format!("Failed to start ggml RPC server at {}: {error}", bin.display());
                let mut s = self.status.write().await;
                s.state = "error".to_string();
                s.last_error = Some(message.clone());
                anyhow::bail!(message);
            }
        };
        *self.child_process.lock().await = Some(child);

        let endpoint = format!("127.0.0.1:{}", self.port);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            let exited = {
                let mut guard = self.child_process.lock().await;
                match guard.as_mut() {
                    Some(process) => process.try_wait().context("Failed to inspect RPC worker process")?,
                    None => anyhow::bail!("RPC worker process disappeared during startup"),
                }
            };
            if let Some(exit) = exited {
                self.child_process.lock().await.take();
                let message = format!("ggml RPC server exited during startup with {exit}");
                let mut s = self.status.write().await;
                s.state = "error".to_string();
                s.last_error = Some(message.clone());
                anyhow::bail!(message);
            }
            if tokio::time::timeout(Duration::from_millis(250), tokio::net::TcpStream::connect(&endpoint)).await.is_ok_and(|r| r.is_ok()) {
                break;
            }
            if tokio::time::Instant::now() >= deadline {
                if let Some(mut process) = self.child_process.lock().await.take() { let _ = process.kill().await; }
                let message = format!("ggml RPC server did not listen on {endpoint} within 10 seconds");
                let mut s = self.status.write().await;
                s.state = "error".to_string();
                s.last_error = Some(message.clone());
                anyhow::bail!(message);
            }
        }

        self.running.store(true, Ordering::SeqCst);
        let mut s = self.status.write().await;
        s.state = "running".to_string();
        s.last_error = None;
        Ok(())
    }

    /// Stops the worker service.
    pub async fn stop(&self) -> Result<()> {
        self.running.store(false, Ordering::SeqCst);

        let mut proc_guard = self.child_process.lock().await;
        if let Some(mut child) = proc_guard.take() {
            let _ = child.kill().await;
        }

        let mut s = self.status.write().await;
        s.state = "stopped".to_string();
        s.peer = None;
        s.held_mb = 0;
        info!("Cluster worker stopped");
        Ok(())
    }

    pub async fn get_status(&self) -> WorkerStatus {
        let exited = {
            let mut guard = self.child_process.lock().await;
            match guard.as_mut() {
                Some(process) => process.try_wait().ok().flatten(),
                None => None,
            }
        };
        if let Some(exit) = exited {
            self.running.store(false, Ordering::SeqCst);
            self.child_process.lock().await.take();
            let mut status = self.status.write().await;
            status.state = "error".to_string();
            status.last_error = Some(format!("ggml RPC server exited with {exit}"));
        }
        let mut s = self.status.read().await.clone();
        let (_, free) = Self::query_ram();
        s.free_ram_mb = free;
        s
    }
}

