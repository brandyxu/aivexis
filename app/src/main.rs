use std::{env, net::SocketAddr, path::Path};

use aivexis::{App, Options};
use anyhow::Context;

fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.trim().is_empty())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let database = if let Some(url) = setting("DATABASE_URL") {
        url
    } else {
        let path = setting("SQLITE_PATH").unwrap_or_else(|| "data/aivexis.db".into());
        if let Some(dir) = Path::new(&path)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        {
            std::fs::create_dir_all(dir).context("无法创建 SQLite 数据目录")?;
        }
        format!("sqlite://{path}?mode=rwc")
    };
    let password = setting("BOOTSTRAP_ADMIN_PASSWORD");
    // 读文件优先，部署可以在初始化后删除文件而不必重写运行环境变量。
    let password_file = setting("BOOTSTRAP_ADMIN_PASSWORD_FILE")
        .map(|path| match std::fs::read_to_string(path) {
            Ok(password) => Ok(Some(password.trim_end_matches(['\n', '\r']).to_owned())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        })
        .transpose()
        .context("无法读取初始化管理员密码文件")?
        .flatten();
    let app = App::connect(
        &database,
        setting("REDIS_URL").as_deref(),
        Options {
            secure_cookies: setting("COOKIE_SECURE").as_deref() == Some("true"),
            public_origin: setting("PUBLIC_ORIGIN"),
            trust_loopback_proxy: setting("TRUST_LOOPBACK_PROXY").as_deref() == Some("true"),
        },
    )
    .await?;
    app.bootstrap(
        setting("BOOTSTRAP_ADMIN_EMAIL").as_deref(),
        password_file.as_deref().or(password.as_deref()),
    )
    .await?;
    let listener = tokio::net::TcpListener::bind(
        setting("LISTEN_ADDR").unwrap_or_else(|| "127.0.0.1:8081".into()),
    )
    .await?;
    tracing::info!(address = %listener.local_addr()?, "Aivexis 已启动");
    axum::serve(
        listener,
        app.router()
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        #[cfg(unix)]
        if let Ok(mut terminate) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! { _ = terminate.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            return;
        }
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}
