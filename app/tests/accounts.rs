use std::net::SocketAddr;

use aivexis::{App, Options};
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;

const ADMIN: &str = "admin@example.test";
const INITIAL: &str = "A-bootstrap-password!";
const CHANGED: &str = "A-rotated-password!";
const MEMBER: &str = "member@example.test";

struct Response {
    status: StatusCode,
    cookie: Option<String>,
    data: Value,
}

async fn call(
    router: &Router,
    method: &str,
    uri: &str,
    cookie: Option<&str>,
    body: Option<Value>,
    trusted: bool,
) -> Response {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .extension(ConnectInfo("127.0.0.1:4040".parse::<SocketAddr>().unwrap()));
    if trusted {
        request = request
            .header("x-aivexis-action", "1")
            .header(header::ORIGIN, "https://console.example.test");
    }
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    let request = if let Some(body) = body {
        request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
    } else {
        request.body(Body::empty())
    }
    .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|h| h.to_str().ok())
        .map(str::to_owned);
    let data = serde_json::from_slice(&to_bytes(response.into_body(), 64 * 1024).await.unwrap())
        .unwrap_or(Value::Null);
    Response {
        status,
        cookie,
        data,
    }
}

async fn login(router: &Router, email: &str, password: &str) -> Response {
    call(
        router,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"email":email,"password":password})),
        true,
    )
    .await
}

fn cookie(response: &Response) -> &str {
    let cookie = response.cookie.as_deref().expect("应返回会话 Cookie");
    assert!(
        cookie.contains("HttpOnly")
            && cookie.contains("SameSite=Strict")
            && cookie.contains("Secure")
    );
    cookie.split(';').next().unwrap()
}

async fn flow(url: &str) {
    let app = App::connect(
        url,
        None,
        Options {
            secure_cookies: true,
            public_origin: Some("https://console.example.test".into()),
            trust_loopback_proxy: false,
        },
    )
    .await
    .unwrap();
    app.bootstrap(Some(ADMIN), Some(INITIAL)).await.unwrap();
    let router = app.clone().router();
    assert_eq!(
        call(&router, "GET", "/api/health", None, None, false)
            .await
            .status,
        200
    );
    assert_eq!(
        call(&router, "GET", "/api/me", None, None, false)
            .await
            .status,
        401
    );
    assert_eq!(
        call(
            &router,
            "POST",
            "/api/auth/login",
            None,
            Some(json!({"email":ADMIN,"password":INITIAL})),
            false
        )
        .await
        .status,
        403
    );
    assert_eq!(login(&router, ADMIN, "bad password").await.status, 401);
    let first = login(&router, "ADMIN@EXAMPLE.TEST", INITIAL).await;
    assert_eq!(first.data["must_change"], 1, "{:?}", first.data);
    let restricted = cookie(&first);
    assert_eq!(
        call(
            &router,
            "GET",
            "/api/dashboard",
            Some(restricted),
            None,
            false
        )
        .await
        .status,
        403
    );
    assert_eq!(
        call(
            &router,
            "POST",
            "/api/me/password",
            Some(restricted),
            Some(json!({"current_password":INITIAL,"new_password":CHANGED})),
            true
        )
        .await
        .status,
        204
    );
    assert_eq!(
        call(&router, "GET", "/api/me", Some(restricted), None, false)
            .await
            .status,
        401
    );
    app.bootstrap(Some(ADMIN), Some(INITIAL)).await.unwrap();
    assert_eq!(login(&router, ADMIN, INITIAL).await.status, 401);
    let admin = login(&router, ADMIN, CHANGED).await;
    let admin_cookie = cookie(&admin);
    let admin_id = admin.data["id"].as_str().unwrap();
    assert_eq!(
        call(
            &router,
            "PATCH",
            &format!("/api/users/{admin_id}"),
            Some(admin_cookie),
            Some(json!({"role":"member","status":"disabled"})),
            true
        )
        .await
        .status,
        403
    );
    assert_eq!(
        call(
            &router,
            "PATCH",
            "/api/me",
            Some(admin_cookie),
            Some(json!({"name":"网关管理员"})),
            true
        )
        .await
        .data["name"],
        "网关管理员"
    );
    let create = json!({"email":MEMBER,"name":"测试成员","role":"member"});
    let member = call(
        &router,
        "POST",
        "/api/users",
        Some(admin_cookie),
        Some(create.clone()),
        true,
    )
    .await;
    assert_eq!(member.status, 201, "{:?}", member.data);
    assert_eq!(
        call(
            &router,
            "POST",
            "/api/users",
            Some(admin_cookie),
            Some(create),
            true
        )
        .await
        .status,
        409
    );
    assert_eq!(
        call(
            &router,
            "GET",
            "/api/users?q=member%40example.test",
            Some(admin_cookie),
            None,
            false
        )
        .await
        .data["total"],
        1
    );
    let temporary = member.data["temporary_password"].as_str().unwrap();
    let id = member.data["user"]["id"].as_str().unwrap();
    let member_url = format!("/api/users/{id}");
    let first_member = login(&router, MEMBER, temporary).await;
    assert_eq!(first_member.data["must_change"], 1);
    assert_eq!(
        call(
            &router,
            "POST",
            "/api/me/password",
            Some(cookie(&first_member)),
            Some(json!({"current_password":temporary,"new_password":CHANGED})),
            true
        )
        .await
        .status,
        204
    );
    let member_now = login(&router, MEMBER, CHANGED).await;
    let member_cookie = cookie(&member_now);
    assert_eq!(
        call(
            &router,
            "GET",
            "/api/users",
            Some(member_cookie),
            None,
            false
        )
        .await
        .status,
        403
    );
    let member_dashboard = call(
        &router,
        "GET",
        "/api/dashboard",
        Some(member_cookie),
        None,
        false,
    )
    .await
    .data;
    assert!(member_dashboard["active_users"].is_null());
    assert!(
        member_dashboard["audit"]
            .as_array()
            .unwrap()
            .iter()
            .all(|log| log["actor_email"] == MEMBER)
    );
    assert_eq!(
        call(
            &router,
            "PATCH",
            &member_url,
            Some(admin_cookie),
            Some(json!({"role":"member","status":"disabled"})),
            true
        )
        .await
        .status,
        200
    );
    assert_eq!(
        call(&router, "GET", "/api/me", Some(member_cookie), None, false)
            .await
            .status,
        401
    );
    assert_eq!(login(&router, MEMBER, CHANGED).await.status, 401);
    assert_eq!(
        call(
            &router,
            "PATCH",
            &member_url,
            Some(admin_cookie),
            Some(json!({"role":"admin","status":"active"})),
            true
        )
        .await
        .status,
        200
    );
    let reset = call(
        &router,
        "POST",
        &format!("{member_url}/password"),
        Some(admin_cookie),
        None,
        true,
    )
    .await;
    assert_eq!(reset.status, 200);
    assert_eq!(reset.data["user"]["must_change"], 1);
    assert_eq!(login(&router, MEMBER, CHANGED).await.status, 401);
    let reset_login = login(
        &router,
        MEMBER,
        reset.data["temporary_password"].as_str().unwrap(),
    )
    .await;
    assert_eq!(
        call(
            &router,
            "GET",
            "/api/users",
            Some(cookie(&reset_login)),
            None,
            false
        )
        .await
        .status,
        403
    );
    let second = login(&router, ADMIN, CHANGED).await;
    assert_eq!(
        call(
            &router,
            "POST",
            "/api/auth/logout",
            Some(cookie(&second)),
            None,
            true
        )
        .await
        .status,
        204
    );
    assert_eq!(
        call(
            &router,
            "GET",
            "/api/me",
            Some(cookie(&second)),
            None,
            false
        )
        .await
        .status,
        401
    );
    let third = login(&router, ADMIN, CHANGED).await;
    assert_eq!(
        call(
            &router,
            "POST",
            "/api/auth/logout-all",
            Some(admin_cookie),
            None,
            true
        )
        .await
        .status,
        204
    );
    assert_eq!(
        call(&router, "GET", "/api/me", Some(cookie(&third)), None, false)
            .await
            .status,
        401
    );

    // 运维只切换登录标识，不改变角色、原邮箱、密码或其他成员的登录方式。
    let pool = sqlx::AnyPool::connect(url).await.unwrap();
    let changed = sqlx::query("UPDATE users SET username=$1 WHERE email=$2")
        .bind("aivexis")
        .bind(ADMIN)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 1);
    assert_eq!(login(&router, ADMIN, CHANGED).await.status, 401);
    let renamed = call(
        &router,
        "POST",
        "/api/auth/login",
        None,
        Some(json!({"identifier":" AIVEXIS ","password":CHANGED})),
        true,
    )
    .await;
    assert_eq!(renamed.status, 200);
    assert_eq!(renamed.data["id"], admin_id);
    assert_eq!(renamed.data["username"], "aivexis");
    assert_eq!(renamed.data["email"], ADMIN);
    assert_eq!(renamed.data["role"], "admin");
    assert_eq!(
        login(
            &router,
            MEMBER,
            reset.data["temporary_password"].as_str().unwrap()
        )
        .await
        .status,
        200
    );
}

#[tokio::test]
async fn accounts_sqlite() {
    let dir = tempfile::tempdir().unwrap();
    flow(&format!(
        "sqlite://{}/aivexis.db?mode=rwc",
        dir.path().display()
    ))
    .await;
}

#[tokio::test]
#[ignore = "需要显式指定空的 PostgreSQL 测试库。禁止连接生产库"]
async fn accounts_postgresql() {
    let uri = std::env::var("AIVEXIS_TEST_DATABASE_URL").expect("请指定空的测试库");
    flow(&uri).await;
}

#[tokio::test]
async fn rejects_repeated_login() {
    let app = App::connect("sqlite::memory:", None, Options::default())
        .await
        .unwrap();
    let router = app.router();
    for _ in 0..10 {
        assert_eq!(
            login(&router, "absent@example.test", "invalid-password")
                .await
                .status,
            401
        );
    }
    assert_eq!(
        login(&router, "absent@example.test", "invalid-password")
            .await
            .status,
        429
    );
}
