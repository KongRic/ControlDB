use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use dbm_core::{ColumnInfo, ConnectionConfig, DatabaseDriver, DbmError, DbmResult, QueryResult};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

/// Transparent SSH local port-forwarding wrapper (`ssh -N -L 127.0.0.1:<local>:<remote_host>:<remote_port>`).
/// Works across all TCP database engines (MySQL, Doris, PostgreSQL, Hologres, Redis) using the
/// system OpenSSH client, `~/.ssh/config`, macOS Keychain, and ssh-agent.
pub struct SshTunnelDriver {
    config: ConnectionConfig,
    factory: Arc<dyn Fn(&ConnectionConfig) -> Arc<dyn DatabaseDriver> + Send + Sync>,
    state: Mutex<Option<ActiveTunnel>>,
}

struct ActiveTunnel {
    child: Child,
    inner: Arc<dyn DatabaseDriver>,
}

impl SshTunnelDriver {
    pub fn new(
        config: &ConnectionConfig,
        factory: impl Fn(&ConnectionConfig) -> Arc<dyn DatabaseDriver> + Send + Sync + 'static,
    ) -> Self {
        Self {
            config: config.clone(),
            factory: Arc::new(factory),
            state: Mutex::new(None),
        }
    }

    async fn ensure_inner(&self) -> DbmResult<Arc<dyn DatabaseDriver>> {
        let mut guard = self.state.lock().await;
        if let Some(active) = guard.as_mut() {
            // Check if the SSH child process is still alive.
            if matches!(active.child.try_wait(), Ok(None)) {
                return Ok(active.inner.clone());
            }
            let _ = active.child.kill().await;
            *guard = None;
        }

        let local_port = allocate_free_local_port()?;
        let forward_spec = format!(
            "127.0.0.1:{local_port}:{}:{}",
            self.config.host, self.config.port
        );
        let ssh_target = if self.config.ssh_user.trim().is_empty() {
            self.config.ssh_host.trim().to_string()
        } else {
            format!(
                "{}@{}",
                self.config.ssh_user.trim(),
                self.config.ssh_host.trim()
            )
        };

        let mut cmd = Command::new("ssh");
        cmd.arg("-N")
            .arg("-L")
            .arg(&forward_spec)
            .arg("-p")
            .arg(self.config.ssh_port.to_string())
            .arg("-o")
            .arg("ExitOnForwardFailure=yes")
            .arg("-o")
            .arg("BatchMode=yes")
            .arg("-o")
            .arg("StrictHostKeyChecking=accept-new")
            .arg("-o")
            .arg("ServerAliveInterval=30")
            .arg("-o")
            .arg("ConnectTimeout=8");

        if let Some(key_path) = self
            .config
            .ssh_key_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            cmd.arg("-i").arg(expand_tilde(key_path));
        }

        cmd.arg(&ssh_target)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);

        let mut child = cmd
            .spawn()
            .map_err(|e| DbmError::Connection(format!("无法启动 SSH 隧道进程: {e}")))?;

        // Poll up to ~5s for the local forwarded port to accept connections.
        let addr = format!("127.0.0.1:{local_port}");
        let mut ready = false;
        for _ in 0..50 {
            if let Ok(Some(status)) = child.try_wait() {
                let mut err_msg = String::new();
                if let Some(mut stderr) = child.stderr.take() {
                    use tokio::io::AsyncReadExt as _;
                    let _ = stderr.read_to_string(&mut err_msg).await;
                }
                let detail = err_msg.trim();
                return Err(DbmError::Connection(if detail.is_empty() {
                    format!("SSH 隧道建立失败（退出码 {status}）")
                } else {
                    format!("SSH 隧道建立失败: {detail}")
                }));
            }
            if TcpStream::connect(&addr).await.is_ok() {
                ready = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        if !ready {
            let _ = child.kill().await;
            return Err(DbmError::Connection(
                "SSH 隧道连接超时，请检查跳板机地址、端口及免密私钥配置。".into(),
            ));
        }

        let mut tunneled_cfg = self.config.clone();
        tunneled_cfg.host = "127.0.0.1".to_string();
        tunneled_cfg.port = local_port;
        let inner = (self.factory)(&tunneled_cfg);

        *guard = Some(ActiveTunnel {
            child,
            inner: inner.clone(),
        });
        Ok(inner)
    }
}

#[async_trait]
impl DatabaseDriver for SshTunnelDriver {
    async fn ping(&self) -> DbmResult<()> {
        self.ensure_inner().await?.ping().await
    }

    async fn list_databases(&self) -> DbmResult<Vec<String>> {
        self.ensure_inner().await?.list_databases().await
    }

    async fn list_tables(&self, database: &str) -> DbmResult<Vec<String>> {
        self.ensure_inner().await?.list_tables(database).await
    }

    async fn list_database_columns(
        &self,
        database: &str,
    ) -> DbmResult<HashMap<String, Vec<ColumnInfo>>> {
        self.ensure_inner()
            .await?
            .list_database_columns(database)
            .await
    }

    async fn primary_key_columns(&self, database: &str, table: &str) -> DbmResult<Vec<String>> {
        self.ensure_inner()
            .await?
            .primary_key_columns(database, table)
            .await
    }

    async fn execute_query(&self, database: Option<&str>, sql: &str) -> DbmResult<QueryResult> {
        self.ensure_inner().await?.execute_query(database, sql).await
    }

    async fn execute_query_with_id(
        &self,
        database: Option<&str>,
        sql: &str,
        query_id: u64,
    ) -> DbmResult<QueryResult> {
        self.ensure_inner()
            .await?
            .execute_query_with_id(database, sql, query_id)
            .await
    }

    async fn cancel_query(&self, query_id: u64) -> DbmResult<()> {
        let inner = {
            let guard = self.state.lock().await;
            guard.as_ref().map(|active| active.inner.clone())
        };
        if let Some(inner) = inner {
            inner.cancel_query(query_id).await?;
        }
        Ok(())
    }

    async fn close(&self) -> DbmResult<()> {
        let mut guard = self.state.lock().await;
        if let Some(mut active) = guard.take() {
            let _ = active.inner.close().await;
            let _ = active.child.kill().await;
        }
        Ok(())
    }
}

fn allocate_free_local_port() -> DbmResult<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| DbmError::Connection(format!("无法分配本地端口用于 SSH 隧道: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| DbmError::Connection(format!("无法获取本地端口: {e}")))?
        .port();
    Ok(port)
}

fn expand_tilde(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("~/")
        && let Ok(home) = std::env::var("HOME")
    {
        return format!("{home}/{rest}");
    }
    raw.to_string()
}
