use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use axum_extra::extract::CookieJar;
use serde::{Deserialize, Serialize};
use sqlx::{AnyConnection, FromRow};
use uuid::Uuid;

use crate::{
    ApiError, App,
    accounts::{admin_from, by_id, log_department, write_lock},
};

type Api<T> = Result<T, ApiError>;

#[derive(Serialize, FromRow)]
pub(crate) struct Department {
    id: String,
    name: String,
    parent_id: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct DepartmentInput {
    name: String,
    parent_id: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct MemberQuery {
    department_id: Option<String>,
    page: Option<u32>,
}

#[derive(Serialize, FromRow)]
struct Member {
    id: String,
    name: String,
    email: String,
    status: String,
}

#[derive(Serialize)]
pub(crate) struct MemberPage {
    items: Vec<Member>,
    has_more: bool,
}

fn name(raw: &str) -> Api<&str> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "部门名称须为 1–64 个字符，且不含控制字符",
        ));
    }
    Ok(name)
}

fn conflict(message: &'static str) -> ApiError {
    ApiError::new(StatusCode::CONFLICT, message)
}

fn write_error(error: sqlx::Error) -> ApiError {
    if error
        .as_database_error()
        .is_some_and(|error| error.is_unique_violation())
    {
        conflict("同一上级下已存在同名部门")
    } else {
        error.into()
    }
}

async fn find(conn: &mut AnyConnection, id: &str) -> Api<Department> {
    sqlx::query_as("SELECT id, name, parent_id FROM departments WHERE id=$1")
        .bind(id)
        .fetch_optional(conn)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "部门不存在"))
}

pub(crate) async fn list(State(app): State<App>, jar: CookieJar) -> Api<Json<Vec<Department>>> {
    let mut conn = app.db.acquire().await?;
    admin_from(&mut conn, &jar).await?;
    // 部门元数据以平面列表返回，不递归序列化；人员随分支展开再分页加载。
    Ok(Json(
        sqlx::query_as("SELECT id, name, parent_id FROM departments ORDER BY name, id")
            .fetch_all(&mut *conn)
            .await?,
    ))
}

pub(crate) async fn members(
    State(app): State<App>,
    jar: CookieJar,
    Query(query): Query<MemberQuery>,
) -> Api<Json<MemberPage>> {
    const SIZE: usize = 30;
    let mut conn = app.db.acquire().await?;
    admin_from(&mut conn, &jar).await?;
    let page = query.page.unwrap_or(1).max(1);
    let offset = i64::from(page - 1) * SIZE as i64;
    let mut items = if let Some(id) = query.department_id {
        find(&mut conn, &id).await?;
        sqlx::query_as("SELECT u.id, u.name, u.email, u.status FROM department_members m JOIN users u ON u.id=m.user_id WHERE m.department_id=$1 ORDER BY u.name, u.id LIMIT $2 OFFSET $3")
            .bind(id).bind((SIZE + 1) as i64).bind(offset).fetch_all(&mut *conn).await?
    } else {
        // 未分配任何部门的账号才在根显示；移除最后一条归属时会自然回到根目录。
        sqlx::query_as("SELECT u.id, u.name, u.email, u.status FROM users u WHERE NOT EXISTS (SELECT 1 FROM department_members m WHERE m.user_id=u.id) ORDER BY u.name, u.id LIMIT $1 OFFSET $2")
            .bind((SIZE + 1) as i64).bind(offset).fetch_all(&mut *conn).await?
    };
    let has_more = items.len() > SIZE;
    items.truncate(SIZE);
    Ok(Json(MemberPage { items, has_more }))
}

pub(crate) async fn create(
    State(app): State<App>,
    jar: CookieJar,
    Json(input): Json<DepartmentInput>,
) -> Api<(StatusCode, Json<Department>)> {
    let mut tx = write_lock(&app).await?;
    let actor = admin_from(&mut tx, &jar).await?;
    let name = name(&input.name)?;
    if let Some(parent) = &input.parent_id {
        find(&mut tx, parent).await?;
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO departments (id, name, parent_id) VALUES ($1,$2,$3)")
        .bind(&id)
        .bind(name)
        .bind(&input.parent_id)
        .execute(&mut *tx)
        .await
        .map_err(write_error)?;
    log_department(&mut tx, &actor, "department_created", &actor.email, name).await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(Department {
            id,
            name: name.into(),
            parent_id: input.parent_id,
        }),
    ))
}

pub(crate) async fn update(
    State(app): State<App>,
    jar: CookieJar,
    Path(id): Path<String>,
    Json(input): Json<DepartmentInput>,
) -> Api<Json<Department>> {
    let mut tx = write_lock(&app).await?;
    let actor = admin_from(&mut tx, &jar).await?;
    let name = name(&input.name)?;
    let existing = find(&mut tx, &id).await?;
    if let Some(parent) = &input.parent_id
        && existing.parent_id.as_ref() != Some(parent)
    {
        find(&mut tx, parent).await?;
        // 向上检查新上级的完整祖先路径，不设层级常量；共用的写锁保证检查到提交间不会发生交叉移动。
        let would_cycle: i64 = sqlx::query_scalar(
            "WITH RECURSIVE ancestors(id, parent_id) AS (
                SELECT id, parent_id FROM departments WHERE id=$1
                UNION
                SELECT d.id, d.parent_id FROM departments d JOIN ancestors a ON d.id=a.parent_id
            ) SELECT COUNT(*) FROM ancestors WHERE id=$2",
        )
        .bind(parent)
        .bind(&id)
        .fetch_one(&mut *tx)
        .await?;
        if would_cycle != 0 {
            return Err(conflict("不能将部门移到自身或其下级部门"));
        }
    }
    if existing.name != name || existing.parent_id != input.parent_id {
        sqlx::query("UPDATE departments SET name=$2, parent_id=$3 WHERE id=$1")
            .bind(&id)
            .bind(name)
            .bind(&input.parent_id)
            .execute(&mut *tx)
            .await
            .map_err(write_error)?;
        log_department(&mut tx, &actor, "department_updated", &actor.email, name).await?;
    }
    tx.commit().await?;
    Ok(Json(Department {
        id,
        name: name.into(),
        parent_id: input.parent_id,
    }))
}

pub(crate) async fn remove(
    State(app): State<App>,
    jar: CookieJar,
    Path(id): Path<String>,
) -> Api<StatusCode> {
    let mut tx = write_lock(&app).await?;
    let actor = admin_from(&mut tx, &jar).await?;
    let department = find(&mut tx, &id).await?;
    // 不级联删除组织关系，确保操作不会静默丢失成员或下级部门。
    let result = sqlx::query("DELETE FROM departments WHERE id=$1 AND NOT EXISTS (SELECT 1 FROM departments WHERE parent_id=$1) AND NOT EXISTS (SELECT 1 FROM department_members WHERE department_id=$1)")
        .bind(id).execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        return Err(conflict("部门内仍有子部门或成员，请先调整归属"));
    }
    log_department(
        &mut tx,
        &actor,
        "department_deleted",
        &actor.email,
        &department.name,
    )
    .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn membership(
    app: &App,
    jar: &CookieJar,
    id: &str,
    user_id: &str,
    add: bool,
) -> Api<StatusCode> {
    let mut tx = write_lock(app).await?;
    let actor = admin_from(&mut tx, jar).await?;
    let department = find(&mut tx, id).await?;
    let member = by_id(&mut tx, user_id).await?;
    let (sql, action) = if add {
        (
            "INSERT INTO department_members (department_id, user_id) VALUES ($1,$2) ON CONFLICT (department_id, user_id) DO NOTHING",
            "department_member_added",
        )
    } else {
        (
            "DELETE FROM department_members WHERE department_id=$1 AND user_id=$2",
            "department_member_removed",
        )
    };
    // 添加和移除可安全重试；操作只改关系，不删除账号或撤销当前会话。
    if sqlx::query(sql)
        .bind(id)
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected()
        != 0
    {
        log_department(&mut tx, &actor, action, &member.email, &department.name).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn add_member(
    State(app): State<App>,
    jar: CookieJar,
    Path((id, user_id)): Path<(String, String)>,
) -> Api<StatusCode> {
    membership(&app, &jar, &id, &user_id, true).await
}

pub(crate) async fn remove_member(
    State(app): State<App>,
    jar: CookieJar,
    Path((id, user_id)): Path<(String, String)>,
) -> Api<StatusCode> {
    membership(&app, &jar, &id, &user_id, false).await
}
