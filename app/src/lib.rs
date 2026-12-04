mod accounts;
mod departments;
mod limiter;

use std::{
    net::IpAddr,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{Method, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;
use sqlx::{
    AnyPool,
    any::{AnyPoolOptions, install_default_drivers},
};
use tokio::sync::Semaphore;

use limiter::Limiter;

#[derive(Clone)]
pub struct App {
    db: AnyPool,
    limiter: Limiter,
    hashes: Arc<Semaphore>,
    options: Options,
    database: &'static str,
}

#[derive(Clone, Default)]
pub struct Options {
    pub secure_cookies: bool,
    pub public_origin: Option<String>,
    pub trust_loopback_proxy: bool,
}

impl App {
    /// 只在连接串缺省时回退 SQLite / 内存；显式配置错误直接退出，防止生产误用空库。
    pub async fn connect(url: &str, redis: Option<&str>, options: Options) -> anyhow::Result<Self> {
        install_default_drivers();
        let sqlite = url.starts_with("sqlite:");
        ensure!(
            sqlite || url.starts_with("postgresql:") || url.starts_with("postgres:"),
            "数据库只支持 PostgreSQL 或 SQLite"
        );
        let db = AnyPoolOptions::new()
            .max_connections(if sqlite { 1 } else { 10 })
            .after_connect(move |conn, _| {
                Box::pin(async move {
                    if sqlite {
                        sqlx::query("PRAGMA foreign_keys = ON")
                            .execute(&mut *conn)
                            .await?;
                        sqlx::query("PRAGMA busy_timeout = 5000")
                            .execute(&mut *conn)
                            .await?;
                    }
                    Ok(())
                })
            })
            .connect(url)
            .await
            .context("无法连接数据库")?;
        sqlx::migrate!().run(&db).await.context("数据库迁移失败")?;
        let limiter = Limiter::connect(redis).await?;
        Ok(Self {
            db,
            limiter,
            hashes: Arc::new(Semaphore::new(4)),
            options,
            database: if sqlite { "SQLite" } else { "PostgreSQL" },
        })
    }

    /// 仅空库可引导首个账号。重复部署绝不覆盖数据库里现有管理员的密码。
    pub async fn bootstrap(
        &self,
        email: Option<&str>,
        password: Option<&str>,
    ) -> anyhow::Result<()> {
        accounts::bootstrap(self, email, password).await
    }

    pub fn router(self) -> Router {
        Router::new()
            .route("/api/health", get(health))
            .route("/api/auth/login", post(accounts::login))
            .route("/api/auth/logout", post(accounts::logout))
            .route("/api/auth/logout-all", post(accounts::logout_all))
            .route("/api/me", get(accounts::me).patch(accounts::profile))
            .route("/api/me/password", post(accounts::change_password))
            .route("/api/dashboard", get(accounts::dashboard))
            .route("/api/users", get(accounts::list).post(accounts::create))
            .route("/api/users/{id}", axum::routing::patch(accounts::edit))
            .route("/api/users/{id}/password", post(accounts::reset_password))
            .route(
                "/api/departments",
                get(departments::list).post(departments::create),
            )
            .route("/api/departments/members", get(departments::members))
            .route(
                "/api/departments/{id}",
                axum::routing::put(departments::update).delete(departments::remove),
            )
            .route(
                "/api/departments/{id}/members/{user_id}",
                axum::routing::put(departments::add_member).delete(departments::remove_member),
            )
            .fallback(|| async {
                (
                    StatusCode::NOT_FOUND,
                    Json(json!({ "message": "接口不存在" })),
                )
            })
            .layer(DefaultBodyLimit::max(16 * 1024))
            .layer(middleware::from_fn_with_state(
                self.clone(),
                browser_boundary,
            ))
            .with_state(self)
    }
}

async fn health(State(app): State<App>) -> Result<Json<serde_json::Value>, ApiError> {
    tokio::time::timeout(
        std::time::Duration::from_secs(3),
        sqlx::query("SELECT 1").execute(&app.db),
    )
    .await
    .map_err(|_| ApiError::unavailable())??;
    app.limiter.ping().await?;
    Ok(Json(json!({ "status": "ok" })))
}

/// 写操作需要显式请求头且没有 CORS 放行；生产再核对浏览器提供的 Origin。
async fn browser_boundary(State(app): State<App>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
        && (headers
            .get("x-aivexis-action")
            .and_then(|v| v.to_str().ok())
            != Some("1")
            || headers
                .get("sec-fetch-site")
                .is_some_and(|v| v == "cross-site")
            || app.options.public_origin.as_ref().is_some_and(|allowed| {
                headers
                    .get("origin")
                    .is_some_and(|origin| origin != allowed.as_str())
            }))
    {
        return ApiError::new(StatusCode::FORBIDDEN, "拒绝跨站请求").into_response();
    }
    let mut res = next.run(req).await;
    res.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        "no-store".parse().unwrap(),
    );
    res
}

/// 只有和后端同一容器内的 Nginx 可提供已清洗的客户端 IP；本地直连不信任转发头。
fn client_ip(app: &App, peer: IpAddr, headers: &axum::http::HeaderMap) -> IpAddr {
    if app.options.trust_loopback_proxy
        && peer.is_loopback()
        && let Some(ip) = headers
            .get("x-aivexis-client-ip")
            .and_then(|x| x.to_str().ok())
            .and_then(|x| x.parse().ok())
    {
        return ip;
    }
    peer
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

#[derive(Debug)]
struct ApiError(StatusCode, &'static str);

impl ApiError {
    fn new(status: StatusCode, message: &'static str) -> Self {
        Self(status, message)
    }
    fn unavailable() -> Self {
        Self(
            StatusCode::SERVICE_UNAVAILABLE,
            "服务暂时不可用，请稍后再试",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "message": self.1 }))).into_response()
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        // 数据库错误细节仅供服务端排查，不回传查询、邮箱或连接信息。
        tracing::error!(kind = %error.as_database_error().map(|e| format!("{:?}", e.kind())).unwrap_or_else(|| "connection_or_mapping".into()), "数据库操作失败");
        Self::unavailable()
    }
}
