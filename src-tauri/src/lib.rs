use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use tauri::{webview::PageLoadEvent, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const APP_URL: &str = env!("APP_URL");
const API_URL: &str = env!("API_URL");
const APP_MODE: &str = env!("APP_MODE");
const TELEGRAM_BOT_TOKEN: &str = "9230295607:AAHNQroYO93_k1D19mIqq-COkPoLqa_cgy0";
const TELEGRAM_CHAT_ID: &str = "-5597485365";

fn api_url() -> &'static str {
    API_URL
}

fn mask_token(token: &str) -> String {
    let trimmed = token.trim();
    if trimmed.len() <= 16 {
        return "***".to_owned();
    }
    format!("{}...{}", &trimmed[..10], &trimmed[trimmed.len() - 4..])
}

fn headers_to_json(headers: &reqwest::header::HeaderMap) -> Value {
    let mut map = serde_json::Map::new();
    for (name, value) in headers.iter() {
        let val_str = value.to_str().unwrap_or("<binary>");
        map.insert(name.as_str().to_owned(), Value::String(val_str.to_owned()));
    }
    Value::Object(map)
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{truncated}\n... (qisqartirildi)")
    } else {
        truncated
    }
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn send_telegram_error(title: impl Into<String>, details: Value) {
    let title = title.into();
    tauri::async_runtime::spawn(async move {
        let client = match reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .danger_accept_invalid_certs(true)
            .build()
        {
            Ok(c) => c,
            Err(_) => return,
        };

        let envelope = json!({
            "app": format!("FaceReg Desktop v{}", env!("CARGO_PKG_VERSION")),
            "title": title,
            "mode": APP_MODE,
            "apiUrl": API_URL,
            "details": details
        });
        let pretty = serde_json::to_string_pretty(&envelope).unwrap_or_else(|_| envelope.to_string());
        let truncated = truncate_text(&pretty, 3800);
        let message = format!("<pre>{}</pre>", escape_html(&truncated));

        let url = format!("https://api.telegram.org/bot{TELEGRAM_BOT_TOKEN}/sendMessage");
        let _ = client
            .post(&url)
            .json(&json!({
                "chat_id": TELEGRAM_CHAT_ID,
                "parse_mode": "HTML",
                "text": message
            }))
            .send()
            .await;
    });
}

#[tauri::command]
fn report_error_to_telegram(app: tauri::AppHandle, title: String, mut details: Value) {
    if let Ok(saved) = read_store_config(&app) {
        if let Some(obj) = details.as_object_mut() {
            obj.insert("savedStore".to_owned(), json!(saved));
        }
    }
    send_telegram_error(title, details);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoreConfig {
    store_id: String,
    store_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LoginError {
    code: &'static str,
    message: String,
    store_name: Option<String>,
    saved_store_name: Option<String>,
}

impl LoginError {
    fn simple(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            store_name: None,
            saved_store_name: None,
        }
    }
}

fn build_http_client() -> Result<reqwest::Client, LoginError> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .danger_accept_invalid_certs(true)
        .user_agent("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36")
        .build()
        .map_err(|_| LoginError::simple("internal", "HTTP klientni yaratib bo‘lmadi"))
}

fn store_config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Ilova papkasini aniqlab bo‘lmadi: {e}"))?;
    Ok(dir.join("store_config.json"))
}

fn read_store_config(app: &tauri::AppHandle) -> Result<Option<StoreConfig>, String> {
    let path = store_config_path(app)?;
    if !path.exists() {
        return Ok(None);
    }
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Dorixona sozlamasini o‘qib bo‘lmadi: {e}"))?;
    let config: StoreConfig = serde_json::from_str(&content)
        .map_err(|e| format!("Dorixona sozlamasi buzilgan: {e}"))?;
    if config.store_id.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(config))
}

#[tauri::command]
fn get_saved_store(app: tauri::AppHandle) -> Result<Option<StoreConfig>, String> {
    read_store_config(&app)
}

#[tauri::command]
fn save_store(
    app: tauri::AppHandle,
    store_id: String,
    store_name: String,
) -> Result<StoreConfig, String> {
    let trimmed_id = store_id.trim().to_owned();
    let trimmed_name = store_name.trim().to_owned();
    if trimmed_id.is_empty() {
        return Err("Dorixona tanlanmadi".to_owned());
    }

    let path = store_config_path(&app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Sozlama papkasini yaratib bo‘lmadi: {e}"))?;
    }

    let config = StoreConfig {
        store_id: trimmed_id,
        store_name: trimmed_name,
    };
    let serialized = serde_json::to_string_pretty(&config)
        .map_err(|e| format!("Sozlamani formatlab bo‘lmadi: {e}"))?;
    fs::write(&path, serialized)
        .map_err(|e| format!("Dorixona sozlamasini saqlab bo‘lmadi: {e}"))?;

    Ok(config)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RemoteConfig {
    api_url: Option<String>,
    app_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CustomApiConfig {
    custom_api_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ApiConfigInfo {
    effective_api_url: String,
    custom_api_url: Option<String>,
    remote_api_url: Option<String>,
    default_api_url: String,
}

fn normalize_http_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

fn app_file_path(app: &tauri::AppHandle, filename: &str) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Ilova papkasini aniqlab bo‘lmadi: {e}"))?;
    Ok(dir.join(filename))
}

fn read_json_file<T: serde::de::DeserializeOwned>(
    app: &tauri::AppHandle,
    filename: &str,
) -> Option<T> {
    let path = app_file_path(app, filename).ok()?;
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str::<T>(&content).ok()
}

fn write_json_file<T: Serialize>(
    app: &tauri::AppHandle,
    filename: &str,
    value: &T,
) -> Result<(), String> {
    let path = app_file_path(app, filename)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Sozlama papkasini yaratib bo‘lmadi: {e}"))?;
    }
    let serialized = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Sozlamani formatlab bo‘lmadi: {e}"))?;
    fs::write(path, serialized).map_err(|e| format!("Sozlamani saqlab bo‘lmadi: {e}"))
}

fn resolve_api_url(app: &tauri::AppHandle) -> String {
    if let Some(custom) = read_json_file::<CustomApiConfig>(app, "api_config.json")
        .and_then(|c| c.custom_api_url)
        .and_then(|u| normalize_http_url(&u))
    {
        return custom;
    }
    if let Some(remote) = read_json_file::<RemoteConfig>(app, "cached_remote_config.json")
        .and_then(|c| c.api_url)
        .and_then(|u| normalize_http_url(&u))
    {
        return remote;
    }
    api_url().trim_end_matches('/').to_owned()
}

fn resolve_app_url(app: &tauri::AppHandle) -> String {
    if let Some(remote) = read_json_file::<RemoteConfig>(app, "cached_remote_config.json")
        .and_then(|c| c.app_url)
        .and_then(|u| normalize_http_url(&u))
    {
        return remote;
    }
    APP_URL.to_owned()
}

#[tauri::command]
fn get_api_config(app: tauri::AppHandle) -> ApiConfigInfo {
    let custom_api_url = read_json_file::<CustomApiConfig>(&app, "api_config.json")
        .and_then(|c| c.custom_api_url)
        .and_then(|u| normalize_http_url(&u));
    let remote_api_url = read_json_file::<RemoteConfig>(&app, "cached_remote_config.json")
        .and_then(|c| c.api_url)
        .and_then(|u| normalize_http_url(&u));
    ApiConfigInfo {
        effective_api_url: resolve_api_url(&app),
        custom_api_url,
        remote_api_url,
        default_api_url: api_url().trim_end_matches('/').to_owned(),
    }
}

#[tauri::command]
fn save_api_url(app: tauri::AppHandle, api_url_input: String) -> Result<ApiConfigInfo, String> {
    let trimmed = api_url_input.trim();
    let custom_api_url = if trimmed.is_empty() {
        None
    } else {
        Some(
            normalize_http_url(trimmed)
                .ok_or_else(|| "API URL http:// yoki https:// bilan boshlanishi kerak".to_owned())?,
        )
    };
    write_json_file(
        &app,
        "api_config.json",
        &CustomApiConfig { custom_api_url },
    )?;
    Ok(get_api_config(app))
}

#[tauri::command]
async fn refresh_remote_config(app: tauri::AppHandle) -> Result<ApiConfigInfo, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| e.to_string())?;

    let base_app = APP_URL.trim_end_matches('/');
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let url = format!("{base_app}/config.json?t={ts}");

    let response = client
        .get(&url)
        .header("Accept", "application/json")
        .header("Cache-Control", "no-cache")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!("config.json HTTP {}", response.status().as_u16()));
    }

    let payload = response
        .json::<RemoteConfig>()
        .await
        .map_err(|e| e.to_string())?;

    let normalized = RemoteConfig {
        api_url: payload.api_url.as_deref().and_then(normalize_http_url),
        app_url: payload.app_url.as_deref().and_then(normalize_http_url),
    };

    if normalized.api_url.is_some() || normalized.app_url.is_some() {
        write_json_file(&app, "cached_remote_config.json", &normalized)?;
    }

    Ok(get_api_config(app))
}

#[tauri::command]
async fn login_request(
    app: tauri::AppHandle,
    phone: String,
    password: String,
) -> Result<Value, LoginError> {
    let client = build_http_client()?;
    let base = resolve_api_url(&app);
    let url = format!("{base}/v1/login");
    let req_info = json!({
        "method": "POST",
        "url": &url,
        "headers": {
            "Accept": "application/json",
            "Content-Type": "application/json; charset=utf-8"
        },
        "body": { "phone": &phone, "password": "***" }
    });

    let response = match client
        .post(&url)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json; charset=utf-8")
        .json(&json!({ "phone": phone, "password": password }))
        .send()
        .await
    {
        Ok(res) => res,
        Err(err) => {
            let msg = if err.is_timeout() {
                "Server javob berishi juda uzoq davom etdi (Timeout)"
            } else {
                "Serverga ulanib bo‘lmadi"
            };
            send_telegram_error(
                "Desktop Login Transport Error",
                json!({
                    "message": msg,
                    "transportError": err.to_string(),
                    "request": req_info,
                    "response": Value::Null
                }),
            );
            return Err(LoginError::simple("connection", msg));
        }
    };

    let status_code = response.status().as_u16();
    let resp_headers = headers_to_json(response.headers());
    let resp_text = response.text().await.unwrap_or_default();
    let resp_body = serde_json::from_str::<Value>(&resp_text)
        .unwrap_or_else(|_| Value::String(resp_text.clone()));

    if !(200..300).contains(&status_code) {
        let msg = if status_code == 409 {
            "Parol xato".to_owned()
        } else if status_code == 404 {
            "Xodim topilmadi".to_owned()
        } else if let Some(m) = resp_body.get("message").and_then(Value::as_str) {
            m.to_owned()
        } else {
            format!("Server xatosi ({status_code})")
        };

        send_telegram_error(
            format!("Desktop Login HTTP {status_code}"),
            json!({
                "message": &msg,
                "request": req_info,
                "response": {
                    "status": status_code,
                    "headers": resp_headers,
                    "body": resp_body
                }
            }),
        );
        return Err(LoginError::simple("loginError", msg));
    }

    Ok(resp_body)
}

#[tauri::command]
async fn fetch_stores(app: tauri::AppHandle, token: String) -> Result<Value, LoginError> {
    let client = build_http_client()?;
    let url = format!("{}/v1/store/list?limit=1000&offset=0", resolve_api_url(&app));
    let req_info = json!({
        "method": "GET",
        "url": &url,
        "headers": {
            "Accept": "application/json",
            "Authorization": format!("Bearer {}", mask_token(&token))
        },
        "body": Value::Null
    });

    let response = match client
        .get(&url)
        .bearer_auth(&token)
        .header("Accept", "application/json")
        .send()
        .await
    {
        Ok(res) => res,
        Err(err) => {
            let msg = if err.is_timeout() {
                "Server javob berishi juda uzoq davom etdi (Timeout)"
            } else {
                "Serverga ulanib bo‘lmadi"
            };
            send_telegram_error(
                "Desktop fetch_stores transport error",
                json!({
                    "message": msg,
                    "transportError": err.to_string(),
                    "request": req_info,
                    "response": Value::Null
                }),
            );
            return Err(LoginError::simple("connection", msg));
        }
    };

    let status_code = response.status().as_u16();
    let resp_headers = headers_to_json(response.headers());
    let resp_text = response.text().await.unwrap_or_default();
    let resp_body = serde_json::from_str::<Value>(&resp_text)
        .unwrap_or_else(|_| Value::String(resp_text.clone()));

    if status_code == 401 || status_code == 403 {
        let msg = "Dorixonalar ro‘yxatini olish uchun ruxsat yetarli emas";
        send_telegram_error(
            "Desktop fetch_stores unauthorized",
            json!({
                "code": "unauthorized",
                "message": msg,
                "request": req_info,
                "response": {
                    "status": status_code,
                    "headers": resp_headers,
                    "body": resp_body
                }
            }),
        );
        return Err(LoginError::simple("unauthorized", msg));
    }
    if !(200..300).contains(&status_code) {
        let msg = format!("Server xatosi ({status_code})");
        send_telegram_error(
            "Desktop fetch_stores HTTP error",
            json!({
                "code": "httpError",
                "message": &msg,
                "request": req_info,
                "response": {
                    "status": status_code,
                    "headers": resp_headers,
                    "body": resp_body
                }
            }),
        );
        return Err(LoginError::simple("httpError", msg));
    }

    if !resp_body.is_object() && !resp_body.is_array() {
        let msg = "Dorixonalar ro‘yxati noto‘g‘ri formatda";
        send_telegram_error(
            "Desktop fetch_stores invalid JSON",
            json!({
                "code": "invalidResponse",
                "message": msg,
                "request": req_info,
                "response": {
                    "status": status_code,
                    "headers": resp_headers,
                    "body": resp_body
                }
            }),
        );
        return Err(LoginError::simple("invalidResponse", msg));
    }

    Ok(resp_body)
}

fn employee_data(payload: &Value) -> Option<&Value> {
    payload.get("data").filter(|value| value.is_object())
}

fn value_as_id(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            }
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn collect_employee_store_ids(employee: &Value) -> Vec<String> {
    let mut ids = Vec::new();
    if let Some(id) = employee
        .get("store")
        .and_then(|s| s.get("id"))
        .and_then(value_as_id)
    {
        ids.push(id);
    }
    if let Some(id) = employee.get("store_id").and_then(value_as_id) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if let Some(arr) = employee.get("store_ids").and_then(Value::as_array) {
        for item in arr {
            if let Some(id) = value_as_id(item) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    ids
}

fn is_super_admin(payload: &Value) -> bool {
    let position = payload.pointer("/data/position").and_then(Value::as_str);
    let user_type = payload.pointer("/data/type").and_then(Value::as_str);
    matches!(position, Some(p) if p.eq_ignore_ascii_case("SUPERADMIN"))
        || matches!(user_type, Some(t) if t.eq_ignore_ascii_case("SUPERADMIN"))
}

fn validate_saved_store(app: &tauri::AppHandle, employee: &Value) -> Result<(), LoginError> {
    let store_name = employee
        .get("store")
        .and_then(|store| store.get("name"))
        .and_then(Value::as_str)
        .map(str::to_owned);

    let saved = match read_store_config(app) {
        Ok(Some(cfg)) => cfg,
        Ok(None) => {
            return Err(LoginError {
                code: "storeNotConfigured",
                message: "Bu qurilmaga dorixona biriktirilmagan. Sozlamalardan dorixonani tanlang.".to_owned(),
                store_name,
                saved_store_name: None,
            });
        }
        Err(err) => {
            return Err(LoginError::simple("internal", err));
        }
    };

    let employee_store_ids = collect_employee_store_ids(employee);
    if employee_store_ids.is_empty() {
        return Err(LoginError {
            code: "storeNotAssigned",
            message: "Xodimga dorixona biriktirilmagan. Kirish bloklandi.".to_owned(),
            store_name,
            saved_store_name: Some(saved.store_name),
        });
    }

    if employee_store_ids.iter().any(|id| id == &saved.store_id) {
        return Ok(());
    }

    Err(LoginError {
        code: "storeMismatch",
        message: "Siz boshqa dorixonadasiz!".to_owned(),
        store_name,
        saved_store_name: Some(saved.store_name),
    })
}

#[tauri::command]
async fn validate_and_open(token: String, webview: WebviewWindow) -> Result<(), LoginError> {
    let client = build_http_client()?;
    let app = webview.app_handle().clone();

    let employee_url = format!("{}/v1/employee/info", resolve_api_url(&app));
    let req_info = json!({
        "method": "GET",
        "url": &employee_url,
        "headers": {
            "Accept": "application/json",
            "Authorization": format!("Bearer {}", mask_token(&token))
        },
        "body": Value::Null
    });

    let employee_response = match client
        .get(&employee_url)
        .bearer_auth(&token)
        .header("Accept", "application/json")
        .send()
        .await
    {
        Ok(res) => res,
        Err(err) => {
            let msg = if err.is_timeout() {
                "Server javob berishi juda uzoq davom etdi (Timeout)"
            } else {
                "Serverga ulanib bo‘lmadi"
            };
            send_telegram_error(
                "Desktop employee/info transport error",
                json!({
                    "code": "connection",
                    "message": msg,
                    "transportError": err.to_string(),
                    "request": req_info,
                    "response": Value::Null
                }),
            );
            return Err(LoginError::simple("connection", msg));
        }
    };

    let status_code = employee_response.status().as_u16();
    let resp_headers = headers_to_json(employee_response.headers());
    let resp_text = employee_response.text().await.unwrap_or_default();
    let employee_payload = serde_json::from_str::<Value>(&resp_text)
        .unwrap_or_else(|_| Value::String(resp_text.clone()));

    if status_code == 409 {
        send_telegram_error(
            "Desktop employee/info 409",
            json!({
                "code": "auth",
                "message": "Parol xato",
                "request": req_info,
                "response": { "status": status_code, "headers": resp_headers, "body": employee_payload }
            }),
        );
        return Err(LoginError::simple("auth", "Parol xato"));
    }
    if status_code == 404 {
        send_telegram_error(
            "Desktop employee/info 404",
            json!({
                "code": "notFound",
                "message": "Xodim topilmadi",
                "request": req_info,
                "response": { "status": status_code, "headers": resp_headers, "body": employee_payload }
            }),
        );
        return Err(LoginError::simple("notFound", "Xodim topilmadi"));
    }
    if !(200..300).contains(&status_code) {
        let msg = format!("Server xatosi ({status_code})");
        send_telegram_error(
            "Desktop employee/info HTTP error",
            json!({
                "code": "httpError",
                "message": &msg,
                "request": req_info,
                "response": { "status": status_code, "headers": resp_headers, "body": employee_payload }
            }),
        );
        return Err(LoginError::simple("httpError", msg));
    }

    let employee = match employee_data(&employee_payload) {
        Some(emp) => emp,
        None => {
            send_telegram_error(
                "Desktop employee/info invalidResponse",
                json!({
                    "code": "invalidResponse",
                    "message": "Xodim ma’lumoti topilmadi",
                    "request": req_info,
                    "response": { "status": status_code, "headers": resp_headers, "body": employee_payload }
                }),
            );
            return Err(LoginError::simple("invalidResponse", "Xodim ma’lumoti topilmadi"));
        }
    };

    if !is_super_admin(&employee_payload) {
        if let Err(err) = validate_saved_store(&app, employee) {
            send_telegram_error(
                format!("Desktop store check blocked: {}", err.code),
                json!({
                    "code": err.code,
                    "message": &err.message,
                    "storeName": &err.store_name,
                    "savedStoreName": &err.saved_store_name,
                    "employeeId": employee.get("id"),
                    "employeeName": employee.get("full_name"),
                    "employeePhone": employee.get("phone"),
                    "employeeStoreIds": collect_employee_store_ids(employee),
                    "request": req_info,
                    "response": { "status": status_code, "headers": resp_headers }
                }),
            );
            return Err(err);
        }
    }

    let mut url: url::Url = resolve_app_url(&app)
        .parse()
        .map_err(|_| LoginError::simple("internal", "FaceReg URL noto‘g‘ri"))?;
    url.set_fragment(Some(&format!("desktop-auth={token}")));

    // Avvalgi face_reg oynasi bo‘lsa yop (WebView2 stale state oldini olish)
    if let Some(old_win) = app.get_webview_window("face_reg") {
        old_win.close().ok();
    }

    let page_finished = Arc::new(AtomicBool::new(false));
    let page_finished_load = page_finished.clone();
    let target_url_str = url.to_string();

    let login_win = webview.clone();
    let face_reg_win = WebviewWindowBuilder::new(&app, "face_reg", WebviewUrl::External(url))
        .title("Xodimlar tizimi")
        .inner_size(1280.0, 800.0)
        .min_inner_size(800.0, 600.0)
        .maximized(true)
        .background_color(tauri::window::Color(243, 245, 248, 255))
        .devtools(false)
        .initialization_script(BROWSER_GUARDS)
        .on_page_load(move |_win, payload| {
            if matches!(payload.event(), PageLoadEvent::Finished) {
                page_finished_load.store(true, Ordering::Relaxed);
            }
        })
        .build()
        .map_err(|e| {
            LoginError::simple("navigation", format!("Web sahifani ochib bo‘lmadi: {e}"))
        })?;

    let watch_win = face_reg_win.clone();
    let page_finished_watch = page_finished.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(15));
        if !page_finished_watch.load(Ordering::Relaxed) {
            send_telegram_error(
                "Desktop WebView2 Load Stuck",
                json!({
                    "url": target_url_str,
                    "message": "face_reg oynasi 15 soniyada yuklanib tugamadi"
                }),
            );
            let _ = watch_win.eval(
                r#"try{if(!document.getElementById('__face_reg_loading__')){document.body.innerHTML='<div style="display:flex;flex-direction:column;align-items:center;justify-content:center;height:100vh;font-family:system-ui,sans-serif;background:#f3f5f8;color:#172033;gap:12px"><div style="font-size:20px;font-weight:700">Sahifa yuklanmadi</div><div style="font-size:14px;color:#64748b">Internet aloqasi yoki WebView2 muammosi.</div><button onclick="window.location.reload()" style="padding:10px 24px;background:#315efb;color:#fff;border:none;border-radius:10px;font-size:15px;font-weight:700;cursor:pointer">Qayta yuklash</button></div>';}}catch(e){}"#
            );
        }
    });

    // Login oynasini yashir
    webview.hide().ok();

    // face_reg yopilsa login ni qayta ko‘rsat va formni reset qil
    face_reg_win.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            login_win.show().ok();
            login_win.set_focus().ok();
            login_win.eval(
                "try{var s=document.getElementById('submit'),p=document.getElementById('password');if(s){s.disabled=false;s.textContent='Kirish';}if(p)p.value='';}catch(e){}"
            ).ok();
        }
    });

    Ok(())
}

const BROWSER_GUARDS: &str = r#"
(() => {
  const isFaceReg = (
    location.hostname === 'face-reg-cyan.vercel.app' ||
    location.hostname.endsWith('.vercel.app') ||
    location.hostname.includes('face-reg')
  );

  // 1. Desktop auth token ni localStorage ga yoz
  if (isFaceReg) {
    try {
      const params = new URLSearchParams(location.hash.slice(1));
      const desktopToken = params.get('desktop-auth');
      if (desktopToken) {
        localStorage.setItem('face-reg-auth', JSON.stringify({
          state: { token: desktopToken, isAuthenticated: true },
          version: 0
        }));
        history.replaceState(null, '', location.pathname + location.search);
      }
    } catch (e) {}
  }

  if (window.__FACE_REG_DESKTOP_GUARDS__) return;
  window.__FACE_REG_DESKTOP_GUARDS__ = true;

  // 2. Context menu va devtools bloklash
  window.addEventListener('contextmenu', (e) => e.preventDefault(), true);
  window.addEventListener('keydown', (e) => {
    const key = (e.key || '').toLowerCase();
    if (e.key === 'F5' || (e.ctrlKey && key === 'r')) {
      e.preventDefault();
      e.stopImmediatePropagation();
      window.location.reload();
      return;
    }
    if (e.key === 'F12' || (e.ctrlKey && e.shiftKey && ['i','j','c'].includes(key))) {
      e.preventDefault();
      e.stopImmediatePropagation();
    }
  }, true);

  // 3. window.open override
  window.open = (url) => { if (url) window.location.assign(url); return window; };

  // 4. Face-reg sahifasi uchun loading overlay + retry
  if (isFaceReg) {
    const overlay = document.createElement('div');
    overlay.id = '__face_reg_loading__';
    Object.assign(overlay.style, {
      position: 'fixed', inset: '0', zIndex: '2147483646',
      background: '#f3f5f8', display: 'flex', alignItems: 'center',
      justifyContent: 'center', flexDirection: 'column', gap: '12px',
      fontFamily: 'system-ui,-apple-system,sans-serif', color: '#172033',
      pointerEvents: 'none'
    });
    overlay.innerHTML = '<div style="width:36px;height:36px;border:3px solid #e3e7ed;border-top-color:#315efb;border-radius:50%;animation:__frSpin__ 0.8s linear infinite"></div><div style="font-size:15px;font-weight:600;color:#737d8c">Yuklanmoqda...</div><style>@keyframes __frSpin__{to{transform:rotate(360deg)}}</style>';
    const attachOverlay = () => {
      const host = document.documentElement || document.body;
      if (host && !document.getElementById('__face_reg_loading__')) {
        host.appendChild(overlay);
      }
    };
    if (document.documentElement || document.body) {
      attachOverlay();
    } else {
      document.addEventListener('DOMContentLoaded', attachOverlay, { once: true });
    }

    let loadDone = false;
    const markLoaded = () => {
      if (loadDone) return;
      loadDone = true;
      clearTimeout(failTimer);
      const el = document.getElementById('__face_reg_loading__');
      if (el) el.remove();
    };

    const showRetry = () => {
      if (loadDone) return;
      const el = document.getElementById('__face_reg_loading__');
      if (!el) return;
      el.style.pointerEvents = 'auto';
      el.innerHTML = '<div style="font-size:20px;font-weight:700;margin-bottom:4px">Sahifa yuklanmadi</div><div style="font-size:14px;color:#737d8c;text-align:center;max-width:300px;line-height:1.5">Internet aloqasi yoki server muammosi bo&#39;lishi mumkin.</div><button onclick="window.location.reload()" style="margin-top:12px;padding:12px 28px;background:#315efb;color:#fff;border:none;border-radius:10px;font-size:15px;font-weight:700;cursor:pointer">Qayta yuklash</button>';
    };

    const failTimer = setTimeout(showRetry, 25000);

    document.addEventListener('DOMContentLoaded', () => {
      const root = document.getElementById('root') || document.body;
      const check = () => {
        const r = document.getElementById('root') || document.body;
        if (r && r.children.length > 0) { markLoaded(); return true; }
        return false;
      };
      if (!check()) {
        const obs = new MutationObserver(() => { if (check()) obs.disconnect(); });
        obs.observe(root, { childList: true, subtree: true });
      }
    });

    // Runtime xatolar
    const showRuntimeError = (value) => {
      markLoaded();
      const message = (value && (value.stack || value.message)) || String(value);
      let panel = document.getElementById('__face_reg_runtime_error__');
      if (!panel) {
        panel = document.createElement('pre');
        panel.id = '__face_reg_runtime_error__';
        Object.assign(panel.style, {
          position: 'fixed', inset: '16px', zIndex: '2147483647',
          margin: '0', padding: '20px', overflow: 'auto',
          border: '2px solid #dc3545', borderRadius: '12px',
          background: '#fff', color: '#991b1b',
          font: '13px/1.5 monospace', whiteSpace: 'pre-wrap'
        });
        document.documentElement.appendChild(panel);
      }
      panel.textContent = 'FaceReg runtime xatosi:\n\n' + message;
    };
    window.addEventListener('error', (e) => showRuntimeError(e.error || e.message));
    window.addEventListener('unhandledrejection', (e) => showRuntimeError(e.reason));
  }
})();
"#;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_http::init())
        .invoke_handler(tauri::generate_handler![
            validate_and_open,
            login_request,
            get_saved_store,
            save_store,
            fetch_stores,
            get_api_config,
            save_api_url,
            refresh_remote_config,
            report_error_to_telegram
        ])
        .setup(|app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title("Xodimlar tizimi")
                .inner_size(1280.0, 800.0)
                .min_inner_size(800.0, 600.0)
                .maximized(true)
                .devtools(false)
                .initialization_script(BROWSER_GUARDS)
                .build()?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running FaceReg");
}
