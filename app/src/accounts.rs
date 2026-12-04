use std::net::SocketAddr;

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use axum::{
    Json,
    extract::{ConnectInfo, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use axum_extra::extract::{
    CookieJar,
    cookie::{Cookie, SameSite},
};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Any, AnyConnection, FromRow, Transaction};
use uuid::Uuid;

use crate::{ApiError, App, client_ip, now};

type Api<T> = Result<T, ApiError>;
const COOKIE: &str = "aivexis_session";
const SESSION_TTL: i64 = 12 * 60 * 60;
const USER_FIELDS: &str =
    "id, email, username, name, role, status, must_change, created_at, last_login";

#[derive(Serialize, FromRow)]
pub(crate) struct User {
    id: String,
    pub(crate) email: String,
    username: Option<String>,
    name: String,
    role: String,
    status: String,
    must_change: i32,
    created_at: i64,
    last_login: Option<i64>,
}

#[derive(FromRow)]
struct Credential {
    id: String,
    password_hash: String,
    status: String,
}

fn invalid(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::BAD_REQUEST, message)
}
fn unauthorized() -> ApiError {
    ApiError::new(StatusCode::UNAUTHORIZED, "请先登录")
}
fn denied(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::FORBIDDEN, message)
}
fn conflict(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, message)
}
fn missing() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "成员不存在")
}

fn validate_email(raw: &str) -> Api<String> {
    let email = raw.trim().to_ascii_lowercase();
    if email.len() > 254
        || !email.is_ascii()
        || email
            .bytes()
            .any(|c| c.is_ascii_whitespace() || c.is_ascii_control())
        || !email.split_once('@').is_some_and(|(a, b)| {
            !a.is_empty()
                && b.contains('.')
                && !b.contains('@')
                && b.split('.').all(|part| !part.is_empty())
        })
    {
        return Err(invalid("请输入有效的邮箱地址"));
    }
    Ok(email)
}

fn validate_name(raw: &str) -> Api<&str> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(invalid("显示名称长度须为 1–64 个字符"));
    }
    Ok(name)
}

fn validate_password(password: &str) -> Api<()> {
    if password.chars().count() < 12 || password.len() > 128 || password.trim().is_empty() {
        return Err(invalid("密码至少 12 个字符，且不可超过 128 字节"));
    }
    Ok(())
}

fn validate_role(role: &str) -> Api<()> {
    if matches!(role, "admin" | "member") {
        Ok(())
    } else {
        Err(invalid("角色无效"))
    }
}

pub(crate) fn digest(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

fn token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Argon2id 使用独立盐；通过并发闸门限制高成本哈希，避免阻塞异步运行时或耗尽内存。
fn argon() -> Argon2<'static> {
    Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(19_456, 2, 1, None).unwrap(),
    )
}

async fn hash_password(app: &App, password: String) -> Api<String> {
    let permit = app
        .hashes
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::unavailable())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        argon()
            .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
            .map(|hash| hash.to_string())
            .map_err(|_| ApiError::unavailable())
    })
    .await
    .map_err(|_| ApiError::unavailable())?
}

async fn verify(app: &App, password: String, hash: Option<String>) -> Api<bool> {
    let permit = app
        .hashes
        .clone()
        .try_acquire_owned()
        .map_err(|_| ApiError::unavailable())?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        // 不存在的账号也执行等成本哈希，减少通过响应时间推测账号是否存在的机会。
        match hash {
            Some(hash) => PasswordHash::new(&hash)
                .is_ok_and(|phc| argon().verify_password(password.as_bytes(), &phc).is_ok()),
            None => {
                let _ =
                    argon().hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng));
                false
            }
        }
    })
    .await
    .map_err(|_| ApiError::unavailable())
}

fn cookie(app: &App, value: String) -> Cookie<'static> {
    Cookie::build((COOKIE, value))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Strict)
        .secure(app.options.secure_cookies)
        .build()
}

fn clear(app: &App, jar: CookieJar) -> CookieJar {
    jar.remove(cookie(app, String::new()))
}

fn session_hash(jar: &CookieJar) -> Api<String> {
    let value = jar.get(COOKIE).ok_or_else(unauthorized)?.value();
    if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(unauthorized());
    }
    Ok(digest(value))
}

async fn user_from(conn: &mut AnyConnection, jar: &CookieJar, restricted_ok: bool) -> Api<User> {
    let sql = format!(
        "SELECT {USER_FIELDS} FROM users WHERE status='active' AND id=(SELECT user_id FROM sessions WHERE token_hash=$1 AND expires_at>$2)"
    );
    let user = sqlx::query_as::<_, User>(&sql)
        .bind(session_hash(jar)?)
        .bind(now())
        .fetch_optional(conn)
        .await?
        .ok_or_else(unauthorized)?;
    if !restricted_ok && user.must_change != 0 {
        return Err(denied("请先修改临时密码"));
    }
    Ok(user)
}

async fn current(app: &App, jar: &CookieJar, restricted_ok: bool) -> Api<User> {
    user_from(&mut *app.db.acquire().await?, jar, restricted_ok).await
}

fn require_admin(user: &User) -> Api<()> {
    if user.role == "admin" {
        Ok(())
    } else {
        Err(denied("仅管理员可执行此操作"))
    }
}

pub(crate) async fn admin_from(conn: &mut AnyConnection, jar: &CookieJar) -> Api<User> {
    let actor = user_from(conn, jar, false).await?;
    require_admin(&actor)?;
    Ok(actor)
}

/// 账户与组织写操作共用此锁：先拿锁，再读权限及层级，避免并发降权或互相移动产生竞态。
pub(crate) async fn write_lock(app: &App) -> Result<Transaction<'static, Any>, sqlx::Error> {
    let mut tx = app.db.begin().await?;
    sqlx::query("UPDATE account_guard SET marker=marker WHERE id=1")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

pub(crate) async fn by_id(conn: &mut AnyConnection, id: &str) -> Api<User> {
    sqlx::query_as::<_, User>(&format!("SELECT {USER_FIELDS} FROM users WHERE id=$1"))
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(missing)
}

async fn log(
    conn: &mut AnyConnection,
    actor: &User,
    action: &str,
    target: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO audit_log (id,actor_id,actor_email,action,target_email,created_at) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(Uuid::new_v4().to_string()).bind(&actor.id).bind(&actor.email).bind(action).bind(target).bind(now())
        .execute(conn).await?;
    Ok(())
}

/// 部门事件保存名称快照；成员归属事件仍保留当时的成员邮箱，避免重命名后丢失上下文。
pub(crate) async fn log_department(
    conn: &mut AnyConnection,
    actor: &User,
    action: &str,
    target: &str,
    department_name: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO audit_log (id,actor_id,actor_email,action,target_email,created_at,target_label) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(Uuid::new_v4().to_string()).bind(&actor.id).bind(&actor.email).bind(action).bind(target).bind(now()).bind(department_name)
        .execute(conn).await?;
    Ok(())
}

async fn revoke(conn: &mut AnyConnection, id: &str) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM sessions WHERE user_id=$1")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub(crate) async fn bootstrap(
    app: &App,
    email: Option<&str>,
    password: Option<&str>,
) -> anyhow::Result<()> {
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(&app.db)
        .await?
        != 0
    {
        return Ok(());
    }
    let email = email.ok_or_else(|| anyhow::anyhow!("首次启动需配置 BOOTSTRAP_ADMIN_EMAIL"))?;
    let pass = password
        .ok_or_else(|| anyhow::anyhow!("首次启动需配置 BOOTSTRAP_ADMIN_PASSWORD 或其密码文件"))?;
    let email = validate_email(email).map_err(|_| anyhow::anyhow!("初始化邮箱不合法"))?;
    validate_password(pass).map_err(|_| anyhow::anyhow!("初始化密码长度不合法"))?;
    let hashed = hash_password(app, pass.to_owned())
        .await
        .map_err(|_| anyhow::anyhow!("无法生成初始密码哈希"))?;
    let mut tx = write_lock(app).await?;
    if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users")
        .fetch_one(&mut *tx)
        .await?
        == 0
    {
        sqlx::query("INSERT INTO users (id,email,name,password_hash,role,status,must_change,created_at) VALUES ($1,$2,$3,$4,'admin','active',1,$5)")
            .bind(Uuid::new_v4().to_string()).bind(email).bind("系统管理员").bind(hashed).bind(now()).execute(&mut *tx).await?;
        tracing::info!("首个管理员已创建，请登录后修改临时密码");
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Deserialize)]
pub(crate) struct Login {
    // 保留旧客户端的 email 字段兼容性；实际允许的标识仍由账户配置决定。
    #[serde(alias = "email")]
    identifier: String,
    password: String,
}

pub(crate) async fn login(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    jar: CookieJar,
    Json(input): Json<Login>,
) -> Api<impl IntoResponse> {
    let ip = client_ip(&app, peer.ip(), &headers).to_string();
    app.limiter.check("login-ip", &ip, 36).await?;
    let denied_login =
        || ApiError::new(StatusCode::UNAUTHORIZED, "账号或密码不正确，或该账号已停用");
    let input_id = input.identifier.trim();
    let uses_email = input_id.contains('@');
    // 配置用户名后只接受新登录标识。邮箱仍用于成员资料及审计，不是第二个登录入口。
    let (identifier, filter) = if uses_email {
        (
            validate_email(input_id).map_err(|_| denied_login())?,
            "email=$1 AND username IS NULL",
        )
    } else {
        if !(3..=64).contains(&input_id.len())
            || !input_id
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'_' | b'-'))
        {
            return Err(denied_login());
        }
        (input_id.to_ascii_lowercase(), "username=$1")
    };
    if input.password.is_empty() || input.password.len() > 128 {
        return Err(denied_login());
    }
    app.limiter
        .check("login-identifier", &identifier, 10)
        .await?;
    let credential = sqlx::query_as::<_, Credential>(&format!(
        "SELECT id,password_hash,status FROM users WHERE {filter}"
    ))
    .bind(&identifier)
    .fetch_optional(&app.db)
    .await?;
    if !verify(
        &app,
        input.password,
        credential.as_ref().map(|c| c.password_hash.clone()),
    )
    .await?
    {
        return Err(denied_login());
    }
    let credential = credential
        .filter(|c| c.status == "active")
        .ok_or_else(denied_login)?;
    let mut tx = write_lock(&app).await?;
    // 哈希计算放在事务之外；原子更新会重新检查密码与状态，防止刚停用的账号取得新会话。
    let updated = sqlx::query(
        "UPDATE users SET last_login=$1 WHERE id=$2 AND status='active' AND password_hash=$3",
    )
    .bind(now())
    .bind(&credential.id)
    .bind(&credential.password_hash)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(denied_login());
    }
    let user = by_id(&mut tx, &credential.id).await?;
    // 在事务内再次确认标识未被换掉，防止改名时正在进行的旧邮箱认证签发新会话。
    if user.username.as_deref().unwrap_or(&user.email) != identifier {
        return Err(denied_login());
    }
    let raw = token();
    sqlx::query("DELETE FROM sessions WHERE expires_at<=$1")
        .bind(now())
        .execute(&mut *tx)
        .await?;
    if let Ok(old) = session_hash(&jar) {
        sqlx::query("DELETE FROM sessions WHERE token_hash=$1")
            .bind(old)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("INSERT INTO sessions (token_hash,user_id,expires_at) VALUES ($1,$2,$3)")
        .bind(digest(&raw))
        .bind(&user.id)
        .bind(now() + SESSION_TTL)
        .execute(&mut *tx)
        .await?;
    log(&mut tx, &user, "login", &user.email).await?;
    tx.commit().await?;
    Ok((jar.add(cookie(&app, raw)), Json(user)))
}

pub(crate) async fn logout(State(app): State<App>, jar: CookieJar) -> Api<impl IntoResponse> {
    if let Ok(hash) = session_hash(&jar) {
        sqlx::query("DELETE FROM sessions WHERE token_hash=$1")
            .bind(hash)
            .execute(&app.db)
            .await?;
    }
    Ok((clear(&app, jar), StatusCode::NO_CONTENT))
}

pub(crate) async fn logout_all(State(app): State<App>, jar: CookieJar) -> Api<impl IntoResponse> {
    let mut tx = write_lock(&app).await?;
    let user = user_from(&mut tx, &jar, false).await?;
    revoke(&mut tx, &user.id).await?;
    log(&mut tx, &user, "logout_all", &user.email).await?;
    tx.commit().await?;
    Ok((clear(&app, jar), StatusCode::NO_CONTENT))
}

pub(crate) async fn me(State(app): State<App>, jar: CookieJar) -> Api<Json<User>> {
    Ok(Json(current(&app, &jar, true).await?))
}

#[derive(Deserialize)]
pub(crate) struct Profile {
    name: String,
}

pub(crate) async fn profile(
    State(app): State<App>,
    jar: CookieJar,
    Json(input): Json<Profile>,
) -> Api<Json<User>> {
    let name = validate_name(&input.name)?;
    let mut tx = write_lock(&app).await?;
    let actor = user_from(&mut tx, &jar, false).await?;
    sqlx::query("UPDATE users SET name=$1 WHERE id=$2")
        .bind(name)
        .bind(&actor.id)
        .execute(&mut *tx)
        .await?;
    log(&mut tx, &actor, "profile_updated", &actor.email).await?;
    let actor = by_id(&mut tx, &actor.id).await?;
    tx.commit().await?;
    Ok(Json(actor))
}

#[derive(Deserialize)]
pub(crate) struct ChangePassword {
    current_password: String,
    new_password: String,
}

pub(crate) async fn change_password(
    State(app): State<App>,
    jar: CookieJar,
    Json(input): Json<ChangePassword>,
) -> Api<impl IntoResponse> {
    let actor = current(&app, &jar, true).await?;
    validate_password(&input.new_password)?;
    if input.current_password.len() > 128 || input.current_password == input.new_password {
        return Err(invalid("新密码必须与当前密码不同"));
    }
    app.limiter.check("change-password", &actor.id, 10).await?;
    let old = sqlx::query_scalar::<_, String>("SELECT password_hash FROM users WHERE id=$1")
        .bind(&actor.id)
        .fetch_one(&app.db)
        .await?;
    if !verify(&app, input.current_password, Some(old.clone())).await? {
        return Err(invalid("当前密码不正确"));
    }
    let new = hash_password(&app, input.new_password).await?;
    let mut tx = write_lock(&app).await?;
    let actor = user_from(&mut tx, &jar, true).await?;
    let res = sqlx::query(
        "UPDATE users SET password_hash=$1,must_change=0 WHERE id=$2 AND password_hash=$3",
    )
    .bind(new)
    .bind(&actor.id)
    .bind(old)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() != 1 {
        return Err(conflict("密码已变更，请重新登录后再试"));
    }
    revoke(&mut tx, &actor.id).await?;
    log(&mut tx, &actor, "password_changed", &actor.email).await?;
    tx.commit().await?;
    Ok((clear(&app, jar), StatusCode::NO_CONTENT))
}

#[derive(Deserialize)]
pub(crate) struct Search {
    q: Option<String>,
    page: Option<u32>,
}

#[derive(Serialize)]
pub(crate) struct Users {
    items: Vec<User>,
    total: i64,
    page: u32,
    page_size: u32,
}

pub(crate) async fn list(
    State(app): State<App>,
    jar: CookieJar,
    Query(query): Query<Search>,
) -> Api<Json<Users>> {
    require_admin(&current(&app, &jar, false).await?)?;
    let needle = query.q.as_deref().unwrap_or("").trim();
    if needle.chars().count() > 128 {
        return Err(invalid("搜索关键词过长"));
    }
    let like = format!(
        "%{}%",
        needle
            .to_ascii_lowercase()
            .replace('!', "!!")
            .replace('%', "!%")
            .replace('_', "!_")
    );
    let predicate = " WHERE (LOWER(email) LIKE $1 ESCAPE '!' OR LOWER(name) LIKE $2 ESCAPE '!')";
    let page = query.page.unwrap_or(1).clamp(1, 100_000);
    let page_size = 15;
    let total = sqlx::query_scalar::<_, i64>(&format!("SELECT COUNT(*) FROM users{predicate}"))
        .bind(&like)
        .bind(&like)
        .fetch_one(&app.db)
        .await?;
    let items = sqlx::query_as::<_, User>(&format!("SELECT {USER_FIELDS} FROM users{predicate} ORDER BY created_at DESC,id DESC LIMIT $3 OFFSET $4"))
        .bind(&like).bind(&like).bind(i64::from(page_size)).bind(i64::from((page - 1) * page_size)).fetch_all(&app.db).await?;
    Ok(Json(Users {
        items,
        total,
        page,
        page_size,
    }))
}

#[derive(Deserialize)]
pub(crate) struct CreateUser {
    name: String,
    email: String,
    role: String,
}

#[derive(Serialize)]
pub(crate) struct TemporaryPassword {
    user: User,
    temporary_password: String,
}

pub(crate) async fn create(
    State(app): State<App>,
    jar: CookieJar,
    Json(input): Json<CreateUser>,
) -> Api<impl IntoResponse> {
    require_admin(&current(&app, &jar, false).await?)?;
    let name = validate_name(&input.name)?;
    let email = validate_email(&input.email)?;
    validate_role(&input.role)?;
    let temporary_password = token()[..32].to_owned();
    let hashed = hash_password(&app, temporary_password.clone()).await?;
    let mut tx = write_lock(&app).await?;
    let actor = user_from(&mut tx, &jar, false).await?;
    require_admin(&actor)?;
    let id = Uuid::new_v4().to_string();
    let row = sqlx::query("INSERT INTO users (id,email,name,password_hash,role,status,must_change,created_at) VALUES ($1,$2,$3,$4,$5,'active',1,$6)")
        .bind(&id).bind(&email).bind(name).bind(hashed).bind(&input.role).bind(now()).execute(&mut *tx).await;
    if row.as_ref().is_err_and(|e| {
        e.as_database_error()
            .is_some_and(|err| err.is_unique_violation())
    }) {
        return Err(conflict("该邮箱已经存在"));
    }
    row?;
    let user = by_id(&mut tx, &id).await?;
    log(&mut tx, &actor, "user_created", &user.email).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(TemporaryPassword {
            user,
            temporary_password,
        }),
    ))
}

#[derive(Deserialize)]
pub(crate) struct EditUser {
    role: String,
    status: String,
}

pub(crate) async fn edit(
    State(app): State<App>,
    jar: CookieJar,
    Path(id): Path<String>,
    Json(input): Json<EditUser>,
) -> Api<Json<User>> {
    validate_role(&input.role)?;
    if !matches!(input.status.as_str(), "active" | "disabled") {
        return Err(invalid("账号状态无效"));
    }
    let mut tx = write_lock(&app).await?;
    let actor = user_from(&mut tx, &jar, false).await?;
    require_admin(&actor)?;
    let target = by_id(&mut tx, &id).await?;
    if actor.id == id {
        return Err(denied("不能更改自己的管理员角色或状态"));
    }
    if target.role == "admin"
        && target.status == "active"
        && (input.role != "admin" || input.status != "active")
    {
        let admins = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM users WHERE role='admin' AND status='active'",
        )
        .fetch_one(&mut *tx)
        .await?;
        if admins <= 1 {
            return Err(conflict("至少保留一位启用的管理员"));
        }
    }
    if target.role != input.role || target.status != input.status {
        sqlx::query("UPDATE users SET role=$1,status=$2 WHERE id=$3")
            .bind(&input.role)
            .bind(&input.status)
            .bind(&id)
            .execute(&mut *tx)
            .await?;
        revoke(&mut tx, &id).await?;
        let action = if target.status != input.status {
            if input.status == "active" {
                "user_enabled"
            } else {
                "user_disabled"
            }
        } else {
            "role_updated"
        };
        log(&mut tx, &actor, action, &target.email).await?;
        if target.status != input.status && target.role != input.role {
            log(&mut tx, &actor, "role_updated", &target.email).await?;
        }
    }
    let result = by_id(&mut tx, &id).await?;
    tx.commit().await?;
    Ok(Json(result))
}

pub(crate) async fn reset_password(
    State(app): State<App>,
    jar: CookieJar,
    Path(id): Path<String>,
) -> Api<Json<TemporaryPassword>> {
    let actor = current(&app, &jar, false).await?;
    require_admin(&actor)?;
    if actor.id == id {
        return Err(denied("请在账号设置中修改自己的密码"));
    }
    let temporary_password = token()[..32].to_owned();
    let hashed = hash_password(&app, temporary_password.clone()).await?;
    let mut tx = write_lock(&app).await?;
    let actor = user_from(&mut tx, &jar, false).await?;
    require_admin(&actor)?;
    let target = by_id(&mut tx, &id).await?;
    sqlx::query("UPDATE users SET password_hash=$1,must_change=1 WHERE id=$2")
        .bind(hashed)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    revoke(&mut tx, &id).await?;
    log(&mut tx, &actor, "password_reset", &target.email).await?;
    let user = by_id(&mut tx, &id).await?;
    tx.commit().await?;
    Ok(Json(TemporaryPassword {
        user,
        temporary_password,
    }))
}

#[derive(FromRow, Serialize)]
struct Audit {
    id: String,
    actor_email: String,
    action: String,
    target_email: String,
    target_label: Option<String>,
    created_at: i64,
}

#[derive(Serialize)]
pub(crate) struct Dashboard {
    active_users: Option<i64>,
    administrators: Option<i64>,
    my_sessions: i64,
    database: &'static str,
    cache: &'static str,
    audit: Vec<Audit>,
}

pub(crate) async fn dashboard(State(app): State<App>, jar: CookieJar) -> Api<Json<Dashboard>> {
    let mut conn = app.db.acquire().await?;
    let actor = user_from(&mut conn, &jar, false).await?;
    let my_sessions = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM sessions WHERE user_id=$1 AND expires_at>$2",
    )
    .bind(&actor.id)
    .bind(now())
    .fetch_one(&mut *conn)
    .await?;
    let base = "SELECT id,actor_email,action,target_email,target_label,created_at FROM audit_log";
    let (active_users, administrators, audit) = if actor.role == "admin" {
        let active =
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM users WHERE status='active'")
                .fetch_one(&mut *conn)
                .await?;
        let admins = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM users WHERE role='admin' AND status='active'",
        )
        .fetch_one(&mut *conn)
        .await?;
        let audit = sqlx::query_as::<_, Audit>(&format!(
            "{base} ORDER BY created_at DESC,id DESC LIMIT 20"
        ))
        .fetch_all(&mut *conn)
        .await?;
        (Some(active), Some(admins), audit)
    } else {
        let audit = sqlx::query_as::<_, Audit>(&format!(
            "{base} WHERE actor_id=$1 ORDER BY created_at DESC,id DESC LIMIT 20"
        ))
        .bind(&actor.id)
        .fetch_all(&mut *conn)
        .await?;
        (None, None, audit)
    };
    Ok(Json(Dashboard {
        active_users,
        administrators,
        my_sessions,
        database: app.database,
        cache: app.limiter.name(),
        audit,
    }))
}
