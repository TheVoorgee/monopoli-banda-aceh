mod admin;
mod board;
mod bot;
mod cards;
mod game;
mod room;
mod store;
mod story;

use std::collections::VecDeque;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, Mutex};
use uuid::Uuid;

use crate::admin::{AdminAuth, AdminAuthError};
use crate::room::{
    AdminRoomSummary, ClientMsg, Member, Room, RoomGlimpse, RoomManager, ServerMsg,
};
use crate::store::Store;

const INDEX_HTML: &str = include_str!("../web/index.html");
const ADMIN_HTML: &str = include_str!("../web/admin.html");
const STYLES_CSS: &str = include_str!("../web/styles.css");
const ICONS_JS: &str = include_str!("../web/icons.js");
const APP_JS: &str = include_str!("../web/app.js");
const ADMIN_JS: &str = include_str!("../web/admin.js");
const AUDIO_JS: &str = include_str!("../web/audio.js");
const CHART_JS: &str = include_str!("../web/chart.js");
const DEVICE_JS: &str = include_str!("../web/device.js");
const FONT_FREDOKA: &[u8] = include_bytes!("../web/fonts/fredoka.woff2");
const FONT_NUNITO: &[u8] = include_bytes!("../web/fonts/nunito.woff2");
const MUSIC: &[u8] = include_bytes!("../web/audio/musik.mp3");
const MANIFEST: &str = include_str!("../web/manifest.webmanifest");
const ICON_192: &[u8] = include_bytes!("../web/icons/192.png");
const ICON_512: &[u8] = include_bytes!("../web/icons/512.png");
const ICON_MASKABLE: &[u8] = include_bytes!("../web/icons/maskable-512.png");
const ICON_APPLE: &[u8] = include_bytes!("../web/icons/apple-180.png");

/// Pesan klien paling besar (penawaran trade) jauh di bawah ini.
const MAX_WS_MESSAGE_BYTES: usize = 16 * 1024;
/// Ping berkala menjaga koneksi lewat proxy/tunnel; browser membalas pong otomatis.
const PING_INTERVAL: Duration = Duration::from_secs(20);
/// Tanpa kabar selama ini berarti koneksi sudah mati (misal Wi-Fi HP putus tanpa close frame).
const CLIENT_TIMEOUT: Duration = Duration::from_secs(50);
/// Batas pesan WebSocket per koneksi dalam satu jendela waktu untuk menahan banjir pesan.
const WS_MSG_LIMIT: usize = 30;
const WS_MSG_WINDOW: Duration = Duration::from_secs(10);
const WS_MAX_CONSECUTIVE_DROPS: u32 = 20;
/// Batas pembuatan room baru per koneksi agar slot room tidak cepat habis oleh spam.
const CREATE_ROOM_LIMIT: usize = 3;
const CREATE_ROOM_WINDOW: Duration = Duration::from_secs(60);

const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; media-src 'self'; connect-src 'self' ws: wss:; object-src 'none'; base-uri 'self'; frame-ancestors 'none'";

struct RateWindow {
    hits: VecDeque<Instant>,
    max: usize,
    window: Duration,
}

impl RateWindow {
    fn new(max: usize, window: Duration) -> Self {
        Self {
            hits: VecDeque::new(),
            max,
            window,
        }
    }

    fn allow(&mut self, now: Instant) -> bool {
        while let Some(&oldest) = self.hits.front() {
            if now.duration_since(oldest) >= self.window {
                self.hits.pop_front();
            } else {
                break;
            }
        }
        if self.hits.len() >= self.max {
            return false;
        }
        self.hits.push_back(now);
        true
    }
}

async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CONTENT_SECURITY_POLICY),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}

fn normalize_authority(raw: &str, default_port: Option<&str>) -> Option<String> {
    let authority = raw.trim().to_ascii_lowercase();
    if authority.is_empty()
        || authority.contains(['/', '?', '#', '@'])
        || authority.chars().any(char::is_whitespace)
    {
        return None;
    }
    if let Some(port) = default_port {
        let suffix = format!(":{port}");
        if let Some(host) = authority.strip_suffix(&suffix) {
            if !host.is_empty() {
                return Some(host.to_string());
            }
        }
    }
    Some(authority)
}

fn is_allowed_ws_origin(headers: &HeaderMap) -> bool {
    let Some(origin_val) = headers.get(header::ORIGIN) else {
        // Klien non-browser (termasuk test) biasanya tidak mengirim header Origin.
        return true;
    };
    let Ok(origin) = origin_val.to_str() else {
        return false;
    };
    let (raw_authority, default_port) = if let Some(rest) = origin.strip_prefix("http://") {
        (rest, "80")
    } else if let Some(rest) = origin.strip_prefix("https://") {
        (rest, "443")
    } else {
        return false;
    };
    let Some(origin_authority) = normalize_authority(raw_authority, Some(default_port)) else {
        return false;
    };
    if let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) {
        if normalize_authority(host, Some(default_port)).as_deref() == Some(origin_authority.as_str())
        {
            return true;
        }
    }
    if let Some(xfh) = headers
        .get("x-forwarded-host")
        .and_then(|v| v.to_str().ok())
    {
        let first = xfh.split(',').next().unwrap_or("");
        if normalize_authority(first, Some(default_port)).as_deref()
            == Some(origin_authority.as_str())
        {
            return true;
        }
    }
    false
}

#[derive(Clone)]
struct AppState {
    manager: RoomManager,
    admin: AdminAuth,
    port: u16,
    lan_ip: Option<String>,
    version: String,
    env_label: Option<String>,
    started_at: Instant,
}

#[derive(Serialize)]
struct ServerInfo {
    name: &'static str,
    port: u16,
    lan_url: Option<String>,
    local_url: String,
    /// Dibaca `deploy/monopoli-update` supaya update tidak memutus permainan
    active_rooms: usize,
    online_players: usize,
    rooms: Vec<RoomGlimpse>,
    hidden_rooms: usize,
    version: String,
    env_label: Option<String>,
    maintenance: bool,
    maintenance_message: Option<String>,
    admin_enabled: bool,
}

#[derive(Deserialize)]
struct AdminLoginReq {
    password: String,
}

#[derive(Serialize)]
struct AdminLoginRes {
    token: String,
}

#[derive(Serialize)]
struct AdminOverviewRes {
    version: String,
    env_label: Option<String>,
    uptime_secs: u64,
    active_rooms: usize,
    total_rooms: usize,
    online_players: usize,
    maintenance: bool,
    maintenance_message: Option<String>,
    rooms: Vec<AdminRoomSummary>,
}

#[derive(Deserialize)]
struct AdminKickReq {
    player_id: usize,
}

#[derive(Deserialize)]
struct AdminCloseReq {
    reason: Option<String>,
}

#[derive(Deserialize)]
struct AdminMaintenanceReq {
    enabled: bool,
    message: Option<String>,
}

#[derive(Deserialize)]
struct AdminBroadcastReq {
    message: String,
}

#[derive(Serialize)]
struct ApiMessage {
    ok: bool,
    message: String,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "monopoli_banda_aceh=info,tower_http=warn".into()),
        )
        .init();

    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3000);

    let version = std::env::var("APP_VERSION")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("v{}", env!("CARGO_PKG_VERSION")));

    let env_label = std::env::var("APP_ENV")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let admin = AdminAuth::from_env();
    let admin_enabled = admin.is_enabled();

    let manager = match std::env::var("DATA_DIR") {
        Ok(dir) if !dir.trim().is_empty() => {
            let store = Store::open(dir.trim()).expect("DATA_DIR tidak bisa ditulis");
            RoomManager::with_store(store).await
        }
        _ => RoomManager::default(),
    };
    let restored = manager.rooms.read().await.len();

    let lan_ip = detect_lan_ip();
    let state = AppState {
        manager: manager.clone(),
        admin,
        port,
        lan_ip: lan_ip.clone(),
        version: version.clone(),
        env_label: env_label.clone(),
        started_at: Instant::now(),
    };

    let app = build_router(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("====================================================");
    println!("  MONOPOLI BANDA ACEH — Server Rust Siap Dimainkan");
    println!("====================================================");
    println!("  Lokal : http://localhost:{port}");
    if let Some(ip) = &lan_ip {
        println!("  LAN   : http://{ip}:{port}  (bagikan ke teman 1 Wi-Fi)");
    }
    println!(
        "  Versi : {version}{}",
        env_label
            .as_deref()
            .map(|e| format!(" [{e}]"))
            .unwrap_or_default()
    );
    if admin_enabled {
        println!("  Admin : http://localhost:{port}/admin (aktif via ADMIN_PASSWORD)");
    }
    if restored > 0 {
        println!("  Room  : {restored} dilanjutkan dari simpanan");
    }
    println!("====================================================");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Gagal bind port server");
    tokio::select! {
        res = axum::serve(listener, app) => res.expect("Server Axum berhenti karena error"),
        _ = shutdown_signal() => println!("Server dihentikan. Sampai jumpa!"),
    }
    manager.save_all().await;
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/admin", get(serve_admin))
        .route("/styles.css", get(serve_css))
        .route("/icons.js", get(|| async { javascript(ICONS_JS) }))
        .route("/app.js", get(|| async { javascript(APP_JS) }))
        .route("/admin.js", get(|| async { javascript(ADMIN_JS) }))
        .route("/audio.js", get(|| async { javascript(AUDIO_JS) }))
        .route("/chart.js", get(|| async { javascript(CHART_JS) }))
        .route("/device.js", get(|| async { javascript(DEVICE_JS) }))
        .route(
            "/fonts/fredoka.woff2",
            get(|| async { media("font/woff2", FONT_FREDOKA) }),
        )
        .route(
            "/fonts/nunito.woff2",
            get(|| async { media("font/woff2", FONT_NUNITO) }),
        )
        .route(
            "/audio/musik.mp3",
            get(|| async { media("audio/mpeg", MUSIC) }),
        )
        .route(
            "/manifest.webmanifest",
            get(|| async { ([(header::CONTENT_TYPE, "application/manifest+json")], MANIFEST) }),
        )
        .route("/icons/192.png", get(|| async { media("image/png", ICON_192) }))
        .route("/icons/512.png", get(|| async { media("image/png", ICON_512) }))
        .route(
            "/icons/maskable-512.png",
            get(|| async { media("image/png", ICON_MASKABLE) }),
        )
        .route(
            "/icons/apple-180.png",
            get(|| async { media("image/png", ICON_APPLE) }),
        )
        .route("/api/info", get(serve_info))
        .route("/api/board", get(serve_board))
        .route("/api/admin/login", post(admin_login))
        .route("/api/admin/logout", post(admin_logout))
        .route("/api/admin/overview", get(admin_overview))
        .route("/api/admin/rooms/{code}/kick", post(admin_kick_player))
        .route("/api/admin/rooms/{code}/close", post(admin_close_room))
        .route("/api/admin/cleanup", post(admin_cleanup))
        .route("/api/admin/maintenance", post(admin_maintenance))
        .route("/api/admin/broadcast", post(admin_broadcast))
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws_handler))
        .with_state(state)
        .layer(middleware::from_fn(security_headers))
}

/// Ctrl+C di terminal, atau SIGTERM dari `docker stop` / systemd.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut term = signal(SignalKind::terminate()).expect("Gagal memasang handler SIGTERM");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

async fn serve_index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn serve_admin() -> Html<&'static str> {
    Html(ADMIN_HTML)
}

async fn serve_css() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], STYLES_CSS)
}

fn javascript(source: &'static str) -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        source,
    )
}

/// Font, musik, dan ikon tidak berubah antar versi, jadi cukup diunduh sekali per perangkat.
fn media(content_type: &'static str, bytes: &'static [u8]) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "public, max-age=2592000"),
        ],
        bytes,
    )
}

async fn serve_info(State(st): State<AppState>) -> Json<ServerInfo> {
    let lan_url = st
        .lan_ip
        .as_ref()
        .map(|ip| format!("http://{ip}:{}", st.port));
    let maintenance_message = st.manager.maintenance_status().await;
    let (rooms, hidden_rooms) = st.manager.glimpses().await;
    Json(ServerInfo {
        name: "Monopoli Banda Aceh",
        port: st.port,
        lan_url,
        local_url: format!("http://localhost:{}", st.port),
        active_rooms: st.manager.active_rooms().await,
        online_players: st.manager.online_players().await,
        rooms,
        hidden_rooms,
        version: st.version.clone(),
        env_label: st.env_label.clone(),
        maintenance: maintenance_message.is_some(),
        maintenance_message,
        admin_enabled: st.admin.is_enabled(),
    })
}

fn admin_err_response(err: AdminAuthError) -> (StatusCode, Json<ApiMessage>) {
    match err {
        AdminAuthError::NotConfigured => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(ApiMessage {
                ok: false,
                message: "Mode admin belum diaktifkan. Atur environment variable ADMIN_PASSWORD di server.".into(),
            }),
        ),
        AdminAuthError::RateLimited(secs) => (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ApiMessage {
                ok: false,
                message: format!("Terlalu banyak percobaan gagal. Coba lagi dalam {secs} detik."),
            }),
        ),
        AdminAuthError::InvalidPassword => (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Password admin salah.".into(),
            }),
        ),
        AdminAuthError::Unauthorized => (
            StatusCode::UNAUTHORIZED,
            Json(ApiMessage {
                ok: false,
                message: "Sesi admin tidak valid atau sudah berakhir. Silakan masuk lagi.".into(),
            }),
        ),
    }
}

async fn require_admin(
    st: &AppState,
    headers: &HeaderMap,
) -> Result<String, (StatusCode, Json<ApiMessage>)> {
    let raw = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    st.admin.verify_bearer(raw).await.map_err(admin_err_response)
}

async fn admin_login(
    State(st): State<AppState>,
    Json(req): Json<AdminLoginReq>,
) -> Result<Json<AdminLoginRes>, (StatusCode, Json<ApiMessage>)> {
    let token = st
        .admin
        .login(&req.password)
        .await
        .map_err(admin_err_response)?;
    Ok(Json(AdminLoginRes { token }))
}

async fn admin_logout(
    State(st): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiMessage>, (StatusCode, Json<ApiMessage>)> {
    let token = require_admin(&st, &headers).await?;
    st.admin.logout(&token).await;
    Ok(Json(ApiMessage {
        ok: true,
        message: "Keluar dari sesi admin.".into(),
    }))
}

async fn admin_overview(
    State(st): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AdminOverviewRes>, (StatusCode, Json<ApiMessage>)> {
    require_admin(&st, &headers).await?;
    let rooms = st.manager.admin_rooms().await;
    let active_rooms = rooms.iter().filter(|r| r.blocks_update).count();
    let online_players = rooms.iter().map(|r| r.online_count).sum();
    let maintenance_message = st.manager.maintenance_status().await;
    Ok(Json(AdminOverviewRes {
        version: st.version.clone(),
        env_label: st.env_label.clone(),
        uptime_secs: st.started_at.elapsed().as_secs(),
        active_rooms,
        total_rooms: rooms.len(),
        online_players,
        maintenance: maintenance_message.is_some(),
        maintenance_message,
        rooms,
    }))
}

async fn admin_kick_player(
    State(st): State<AppState>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(req): Json<AdminKickReq>,
) -> Result<Json<ApiMessage>, (StatusCode, Json<ApiMessage>)> {
    require_admin(&st, &headers).await?;
    match st.manager.admin_kick_player(&code, req.player_id).await {
        Ok(name) => Ok(Json(ApiMessage {
            ok: true,
            message: format!("{name} dikeluarkan dari room {}.", code.to_uppercase()),
        })),
        Err(message) => Err((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage { ok: false, message }),
        )),
    }
}

async fn admin_close_room(
    State(st): State<AppState>,
    headers: HeaderMap,
    Path(code): Path<String>,
    Json(req): Json<AdminCloseReq>,
) -> Result<Json<ApiMessage>, (StatusCode, Json<ApiMessage>)> {
    require_admin(&st, &headers).await?;
    match st.manager.admin_close_room(&code, req.reason).await {
        Ok(notified) => Ok(Json(ApiMessage {
            ok: true,
            message: format!(
                "Room {} ditutup ({notified} pemain terhubung diberi tahu).",
                code.to_uppercase()
            ),
        })),
        Err(message) => Err((
            StatusCode::NOT_FOUND,
            Json(ApiMessage { ok: false, message }),
        )),
    }
}

async fn admin_cleanup(
    State(st): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<ApiMessage>, (StatusCode, Json<ApiMessage>)> {
    require_admin(&st, &headers).await?;
    let removed = st.manager.admin_cleanup_idle().await;
    Ok(Json(ApiMessage {
        ok: true,
        message: if removed == 0 {
            "Tidak ada room kosong atau selesai yang perlu dibersihkan.".into()
        } else {
            format!("{removed} room kosong/selesai berhasil dibersihkan.")
        },
    }))
}

async fn admin_maintenance(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AdminMaintenanceReq>,
) -> Result<Json<ApiMessage>, (StatusCode, Json<ApiMessage>)> {
    require_admin(&st, &headers).await?;
    let active = st.manager.set_maintenance(req.enabled, req.message).await;
    Ok(Json(ApiMessage {
        ok: true,
        message: match active {
            Some(msg) => format!("Mode maintenance aktif: {msg}"),
            None => "Mode maintenance dimatikan. Pemain boleh membuat room lagi.".into(),
        },
    }))
}

async fn admin_broadcast(
    State(st): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AdminBroadcastReq>,
) -> Result<Json<ApiMessage>, (StatusCode, Json<ApiMessage>)> {
    require_admin(&st, &headers).await?;
    let trimmed = req.message.trim();
    if trimmed.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiMessage {
                ok: false,
                message: "Pesan pengumuman tidak boleh kosong.".into(),
            }),
        ));
    }
    let count = st.manager.admin_broadcast(trimmed.to_string()).await;
    Ok(Json(ApiMessage {
        ok: true,
        message: format!("Pengumuman dikirim ke {count} room."),
    }))
}

async fn serve_board() -> Json<Vec<board::TileDef>> {
    Json(board::build_board())
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(st): State<AppState>,
) -> Response {
    if !is_allowed_ws_origin(&headers) {
        return (StatusCode::FORBIDDEN, "Origin WebSocket tidak diizinkan.").into_response();
    }
    ws.max_message_size(MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_socket(socket, st))
        .into_response()
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();

    let write_task = tokio::spawn(async move {
        let mut ping = tokio::time::interval(PING_INTERVAL);
        loop {
            let frame = tokio::select! {
                msg = out_rx.recv() => match msg {
                    Some(text) => Message::Text(text.into()),
                    None => break,
                },
                _ = ping.tick() => Message::Ping(Default::default()),
            };
            if ws_tx.send(frame).await.is_err() {
                break;
            }
        }
    });

    let conn_id = Uuid::new_v4();
    // Pemain dikenali lewat token, bukan ID: ID bergeser kalau ada yang keluar dari lobby.
    let mut active_room: Option<(Arc<Mutex<Room>>, String)> = None;
    let mut ws_limiter = RateWindow::new(WS_MSG_LIMIT, WS_MSG_WINDOW);
    let mut consecutive_drops: u32 = 0;
    let mut create_limiter = RateWindow::new(CREATE_ROOM_LIMIT, CREATE_ROOM_WINDOW);

    while let Ok(Some(Ok(frame))) = tokio::time::timeout(CLIENT_TIMEOUT, ws_rx.next()).await {
        let Message::Text(raw) = frame else {
            if matches!(frame, Message::Close(_)) {
                break;
            }
            continue;
        };

        if !ws_limiter.allow(Instant::now()) {
            if consecutive_drops == 0 {
                send_error(
                    &out_tx,
                    "Terlalu banyak permintaan dalam waktu singkat. Tunggu sebentar.".into(),
                );
            }
            consecutive_drops += 1;
            if consecutive_drops >= WS_MAX_CONSECUTIVE_DROPS {
                break;
            }
            continue;
        }
        consecutive_drops = 0;

        let parsed: Result<ClientMsg, _> = serde_json::from_str(&raw);
        let msg = match parsed {
            Ok(m) => m,
            Err(e) => {
                send_error(&out_tx, format!("Format pesan tidak dikenali: {e}"));
                continue;
            }
        };

        match msg {
            ClientMsg::CreateRoom { name, max_players } => {
                if !create_limiter.allow(Instant::now()) {
                    send_error(
                        &out_tx,
                        "Terlalu sering membuat room. Coba lagi dalam satu menit.".into(),
                    );
                    continue;
                }
                detach_from_room(active_room.take(), conn_id).await;
                let created = state
                    .manager
                    .create_room(name, max_players.unwrap_or(4), conn_id, out_tx.clone())
                    .await;
                match created {
                    Ok((_, pid, token, room)) => {
                        let joined = (Member::Player(pid), token, room);
                        active_room = Some(announce_join(&out_tx, joined).await);
                    }
                    Err(err) => send_error(&out_tx, err),
                }
            }
            ClientMsg::JoinRoom {
                room_code,
                name,
                token,
            } => {
                detach_from_room(active_room.take(), conn_id).await;
                let is_reconnect = token.is_some();
                match state
                    .manager
                    .join_room(&room_code, name, token, conn_id, out_tx.clone())
                    .await
                {
                    Ok(joined) => active_room = Some(announce_join(&out_tx, joined).await),
                    // Sesi lama sudah tidak berlaku: klien harus kembali ke halaman awal.
                    Err(message) if is_reconnect => {
                        send_msg(&out_tx, &ServerMsg::Removed { message })
                    }
                    Err(err) => send_error(&out_tx, err),
                }
            }
            ClientMsg::LeaveRoom => {
                if let Some((room_arc, token)) = active_room.take() {
                    let mut r = room_arc.lock().await;
                    match r.member(&token) {
                        Some(Member::Player(pid)) => {
                            let _ = r.leave(pid);
                        }
                        Some(Member::Spectator(id)) => r.remove_spectator(id),
                        None => continue,
                    }
                    r.broadcast_state();
                }
            }
            action => {
                let Some((room_arc, token)) = active_room.as_ref() else {
                    send_error(&out_tx, "Bergabung atau buat room terlebih dahulu.".into());
                    continue;
                };
                let result: Result<(), String> = {
                    let mut r = room_arc.lock().await;
                    let Some(member) = r.member(token) else {
                        drop(r);
                        active_room = None;
                        continue;
                    };
                    if let ClientMsg::React { text } = &action {
                        if matches!(member, Member::Player(_)) {
                            r.mark_played(Instant::now());
                        }
                        r.react(member, text, Instant::now());
                        continue;
                    }
                    let pid = match member {
                        Member::Player(pid) => pid,
                        Member::Spectator(id) => {
                            let res = spectator_action(&mut r, id, action);
                            match res {
                                Ok(()) => r.broadcast_state(),
                                Err(err) => send_error(&out_tx, err),
                            }
                            continue;
                        }
                    };
                    r.mark_played(Instant::now());
                    let is_chat = matches!(action, ClientMsg::Chat { .. });
                    let res = match action {
                        ClientMsg::AddBot { name } => {
                            if pid != r.game.host_id {
                                Err("Hanya host yang dapat menambahkan Bot AI.".into())
                            } else {
                                let bot_name = name.unwrap_or_else(|| {
                                    let idx = r.game.players.len();
                                    let presets = [
                                        "Teuku Bot",
                                        "Cut AI",
                                        "Bang Sanger Bot",
                                        "Kapten Sabang AI",
                                        "Saudagar Peunayong",
                                    ];
                                    presets[(idx.saturating_sub(1)) % presets.len()].into()
                                });
                                r.game.add_player(bot_name, true).map(|_| ())
                            }
                        }
                        ClientMsg::SelectToken { token_id } => r.game.select_token(pid, &token_id),
                        ClientMsg::KickPlayer { player_id } => r.kick(pid, player_id),
                        ClientMsg::KickSpectator { spectator_id } => {
                            r.kick_spectator(pid, spectator_id)
                        }
                        ClientMsg::TakeSeat => Err("Kamu sudah duduk sebagai pemain.".into()),
                        ClientMsg::SetAutopilot { player_id, enabled } => {
                            r.set_autopilot(pid, player_id, enabled)
                        }
                        ClientMsg::StartGame {
                            rounds,
                            turn_seconds,
                            fast_start,
                        } => r.start(pid, rounds, turn_seconds, fast_start),
                        ClientMsg::Rematch => r.rematch(pid),
                        ClientMsg::RollDice => r.game.roll_dice(pid).map(|_| ()),
                        ClientMsg::PayJailBail => r.game.pay_jail_bail(pid),
                        ClientMsg::UseJailCard => r.game.use_jail_free_card(pid),
                        ClientMsg::BuyProperty => r.game.buy_property(pid),
                        ClientMsg::StartAuction => r.game.start_auction(pid),
                        ClientMsg::PlaceBid { amount } => r.game.place_bid(pid, amount),
                        ClientMsg::PassAuction => r.game.pass_auction(pid),
                        ClientMsg::BuildHouse { tile_id } => r.game.build_house(pid, tile_id),
                        ClientMsg::SellHouse { tile_id } => r.game.sell_house(pid, tile_id),
                        ClientMsg::Mortgage { tile_id } => r.game.mortgage_property(pid, tile_id),
                        ClientMsg::Unmortgage { tile_id } => {
                            r.game.unmortgage_property(pid, tile_id)
                        }
                        ClientMsg::PayDebt => r.game.pay_debt(pid),
                        ClientMsg::DeclareBankruptcy => r.game.declare_bankruptcy(pid),
                        ClientMsg::EndTurn => r.game.end_turn(pid),
                        ClientMsg::ResolveCardChoice { target_id } => {
                            r.game.resolve_card_choice(pid, target_id)
                        }
                        ClientMsg::RespondTax { use_waiver } => {
                            r.game.respond_tax(pid, use_waiver)
                        }
                        ClientMsg::ProposeTrade {
                            to_player,
                            offer_cash,
                            offer_tiles,
                            offer_jail_cards,
                            request_cash,
                            request_tiles,
                            request_jail_cards,
                            replaces_trade_id,
                        } => match replaces_trade_id {
                            Some(old_id) => r.game.counter_trade(
                                old_id,
                                pid,
                                to_player,
                                offer_cash,
                                offer_tiles,
                                offer_jail_cards,
                                request_cash,
                                request_tiles,
                                request_jail_cards,
                            ),
                            None => r.game.propose_trade(
                                pid,
                                to_player,
                                offer_cash,
                                offer_tiles,
                                offer_jail_cards,
                                request_cash,
                                request_tiles,
                                request_jail_cards,
                            ),
                        }
                        .map(|_| ()),
                        ClientMsg::RespondTrade { trade_id, accept } => {
                            r.game.respond_trade(pid, trade_id, accept)
                        }
                        ClientMsg::Chat { text } => r.add_chat(member, text, Instant::now()),
                        ClientMsg::CreateRoom { .. }
                        | ClientMsg::JoinRoom { .. }
                        | ClientMsg::React { .. }
                        | ClientMsg::LeaveRoom => unreachable!(),
                    };
                    if res.is_ok() {
                        if !is_chat {
                            r.note_action(pid);
                        }
                        r.broadcast_state();
                    }
                    res
                };

                if let Err(err) = result {
                    send_error(&out_tx, err);
                }
            }
        }
    }

    detach_from_room(active_room, conn_id).await;
    write_task.abort();
}

/// Penonton hanya boleh mengobrol, atau duduk kalau ada kursi kosong di lobby.
fn spectator_action(room: &mut Room, id: u32, action: ClientMsg) -> Result<(), String> {
    match action {
        ClientMsg::Chat { text } => room.add_chat(Member::Spectator(id), text, Instant::now()),
        ClientMsg::TakeSeat => room.take_seat(id),
        _ => Err("Kamu sedang menonton, jadi belum bisa ikut bermain.".into()),
    }
}

async fn announce_join(
    out_tx: &mpsc::UnboundedSender<String>,
    (member, token, room): (Member, String, Arc<Mutex<Room>>),
) -> (Arc<Mutex<Room>>, String) {
    {
        let mut r = room.lock().await;
        send_msg(out_tx, &r.joined_msg(member, token.clone()));
        r.broadcast_state();
    }
    (room, token)
}

async fn detach_from_room(active: Option<(Arc<Mutex<Room>>, String)>, conn_id: Uuid) {
    let Some((room, token)) = active else { return };
    let mut r = room.lock().await;
    if let Some(member) = r.member(&token) {
        r.detach(member, conn_id);
        r.broadcast_state();
    }
}

fn send_msg(tx: &mpsc::UnboundedSender<String>, msg: &ServerMsg) {
    if let Ok(json) = serde_json::to_string(msg) {
        let _ = tx.send(json);
    }
}

fn send_error(tx: &mpsc::UnboundedSender<String>, message: String) {
    send_msg(tx, &ServerMsg::Error { message });
}

fn detect_lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    let addr = socket.local_addr().ok()?;
    Some(addr.ip().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use tokio_tungstenite::tungstenite::Message as WsMessage;
    use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

    struct Client(WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>);

    impl Client {
        async fn connect(addr: SocketAddr) -> Self {
            Self(connect_async(format!("ws://{addr}/ws")).await.unwrap().0)
        }

        async fn send(&mut self, msg: Value) {
            self.0
                .send(WsMessage::Text(msg.to_string().into()))
                .await
                .unwrap();
        }

        /// Membaca sampai ada pesan yang cocok, supaya test tidak bergantung pada urutan broadcast.
        async fn wait_for(&mut self, what: &str, pred: impl Fn(&Value) -> bool) -> Value {
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    if let WsMessage::Text(t) = self.0.next().await.unwrap().unwrap() {
                        let v: Value = serde_json::from_str(&t).unwrap();
                        if pred(&v) {
                            return v;
                        }
                    }
                }
            })
            .await
            .unwrap_or_else(|_| panic!("tidak menerima: {what}"))
        }
    }

    async fn spawn_server_with_admin(admin_password: Option<&str>) -> SocketAddr {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let app = build_router(AppState {
            manager: RoomManager::default(),
            admin: AdminAuth::new(admin_password.map(String::from)),
            port: addr.port(),
            lan_ip: None,
            version: "test-v1".into(),
            env_label: Some("preview".into()),
            started_at: Instant::now(),
        });
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        addr
    }

    async fn spawn_server() -> SocketAddr {
        spawn_server_with_admin(None).await
    }

    #[tokio::test]
    async fn friends_can_create_join_play_reconnect_and_leave_over_websocket() {
        let addr = spawn_server().await;
        let mut host = Client::connect(addr).await;
        host.send(json!({"type": "create_room", "name": "Cut Nyak", "max_players": 3}))
            .await;
        let joined = host.wait_for("joined", |m| m["type"] == "joined").await;
        let code = joined["room_code"].as_str().unwrap().to_string();

        let mut friend = Client::connect(addr).await;
        friend
            .send(json!({"type": "join_room", "room_code": code.to_lowercase(), "name": "Teuku", "token": null}))
            .await;
        let fj = friend.wait_for("joined", |m| m["type"] == "joined").await;
        assert_eq!(fj["player_id"], 1);

        friend.send(json!({"type": "start_game"})).await;
        friend.wait_for("error", |m| m["type"] == "error").await;
        host.send(json!({"type": "start_game"})).await;
        host.send(json!({"type": "roll_dice"})).await;
        let st = friend
            .wait_for("hasil dadu host", |m| m["state"]["last_dice"].is_array())
            .await;
        assert_eq!(st["state"]["last_dice_player"], 0);

        // Koneksi teman putus lalu masuk lagi dengan token yang sama
        drop(friend);
        host.wait_for("teman offline", |m| {
            m["state"]["players"][1]["connected"] == false
        })
        .await;
        let mut friend = Client::connect(addr).await;
        friend
            .send(json!({"type": "join_room", "room_code": code, "name": "x", "token": fj["token"]}))
            .await;
        let again = friend.wait_for("joined", |m| m["type"] == "joined").await;
        assert_eq!(again["player_id"], 1);

        friend.send(json!({"type": "leave_room"})).await;
        host.wait_for("kursi diambil bot", |m| {
            m["state"]["players"][1]["is_bot"] == true
        })
        .await;
    }

    #[tokio::test]
    async fn page_and_its_media_come_only_from_this_server() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        for (name, source) in [
            ("index.html", INDEX_HTML),
            ("admin.html", ADMIN_HTML),
            ("styles.css", STYLES_CSS),
            ("app.js", APP_JS),
            ("admin.js", ADMIN_JS),
            ("audio.js", AUDIO_JS),
            ("chart.js", CHART_JS),
            ("device.js", DEVICE_JS),
        ] {
            assert!(
                !source.contains("https://"),
                "{name} memuat file dari situs lain"
            );
        }

        let addr = spawn_server().await;
        for (path, kind) in [
            ("/admin", "text/html"),
            ("/admin.js", "application/javascript"),
            ("/audio.js", "application/javascript"),
            ("/chart.js", "application/javascript"),
            ("/device.js", "application/javascript"),
            ("/fonts/fredoka.woff2", "font/woff2"),
            ("/fonts/nunito.woff2", "font/woff2"),
            ("/audio/musik.mp3", "audio/mpeg"),
            ("/manifest.webmanifest", "application/manifest+json"),
            ("/icons/192.png", "image/png"),
            ("/icons/512.png", "image/png"),
            ("/icons/maskable-512.png", "image/png"),
            ("/icons/apple-180.png", "image/png"),
        ] {
            let mut tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
            let request = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
            tcp.write_all(request.as_bytes()).await.unwrap();
            let mut reply = Vec::new();
            tcp.read_to_end(&mut reply).await.unwrap();
            let raw = String::from_utf8_lossy(&reply);
            let head = raw.split("\r\n\r\n").next().unwrap_or(&raw).to_lowercase();
            assert!(head.starts_with("http/1.1 200"), "{path}: {head}");
            assert!(head.contains(kind), "{path}: {head}");
        }
    }

    #[test]
    fn page_offers_exactly_the_reactions_the_server_accepts() {
        for text in crate::room::REACTIONS {
            assert!(APP_JS.contains(&format!("'{text}'")), "{text} tidak ada di app.js");
        }
    }

    #[test]
    fn page_offers_exactly_the_tokens_the_server_accepts() {
        for (id, _, color) in crate::game::TOKEN_PRESETS {
            assert!(
                APP_JS.contains(&format!("id: \"{id}\"")),
                "bidak {id} tidak ada di app.js"
            );
            assert!(
                APP_JS.contains(color),
                "warna {color} untuk {id} tidak ada di app.js"
            );
        }
    }

    #[tokio::test]
    async fn websocket_supports_token_selection_fast_start_and_counter_trade() {
        let addr = spawn_server().await;
        let mut host = Client::connect(addr).await;
        host.send(json!({"type": "create_room", "name": "Rafi", "max_players": 2}))
            .await;
        let hj = host.wait_for("joined", |m| m["type"] == "joined").await;
        let code = hj["room_code"].as_str().unwrap().to_string();

        let mut friend = Client::connect(addr).await;
        friend
            .send(json!({"type": "join_room", "room_code": code, "name": "Cut", "token": null}))
            .await;
        friend.wait_for("joined", |m| m["type"] == "joined").await;

        host.send(json!({"type": "select_token", "token_id": "knight"}))
            .await;
        friend
            .send(json!({"type": "select_token", "token_id": "pawn"}))
            .await;
        host.wait_for("bidak terpilih", |m| {
            m["state"]["players"][0]["token_id"] == "knight"
                && m["state"]["players"][1]["token_id"] == "pawn"
                && m["state"]["players"][1]["color"] == "#db2777"
        })
        .await;

        host.send(json!({"type": "start_game", "rounds": 20, "turn_seconds": 90, "fast_start": true}))
            .await;
        let started = host
            .wait_for("mulai cepat", |m| m["state"]["round_number"] == 1)
            .await;
        assert_eq!(started["state"]["players"][0]["laps_completed"], 1);
        assert_eq!(started["state"]["players"][1]["laps_completed"], 1);

        let tiles = started["state"]["tile_states"].as_array().unwrap();
        let h_tile = tiles.iter().position(|t| t["owner"] == 0).unwrap();
        let f_tile = tiles.iter().position(|t| t["owner"] == 1).unwrap();

        host.send(json!({
            "type": "propose_trade",
            "to_player": 1,
            "offer_cash": 100000,
            "offer_tiles": [h_tile],
            "offer_jail_cards": 0,
            "request_cash": 0,
            "request_tiles": [f_tile],
            "request_jail_cards": 0
        }))
        .await;
        let offered = friend
            .wait_for("tawaran masuk", |m| {
                m["state"]["trades"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty())
            })
            .await;
        let old_id = offered["state"]["trades"][0]["id"].as_u64().unwrap();

        friend
            .send(json!({
                "type": "propose_trade",
                "to_player": 0,
                "offer_cash": 0,
                "offer_tiles": [f_tile],
                "offer_jail_cards": 0,
                "request_cash": 500000,
                "request_tiles": [h_tile],
                "request_jail_cards": 0,
                "replaces_trade_id": old_id
            }))
            .await;
        let countered = host
            .wait_for("tawar balik masuk", |m| {
                m["state"]["trades"]
                    .as_array()
                    .is_some_and(|a| a.len() == 2)
            })
            .await;
        let trades = countered["state"]["trades"].as_array().unwrap();
        assert_eq!(trades[0]["status"], "rejected");
        assert_eq!(trades[1]["status"], "pending");
        assert_eq!(trades[1]["from_player"], 1);
        assert_eq!(trades[1]["request_cash"], 500000);
    }

    async fn http_json(
        addr: SocketAddr,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: Option<&str>,
    ) -> (u16, Value) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
        let payload = body.unwrap_or("");
        let mut req = format!("{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n");
        if let Some(tok) = token {
            req.push_str(&format!("Authorization: Bearer {tok}\r\n"));
        }
        if body.is_some() {
            req.push_str(&format!(
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                payload.len()
            ));
        }
        req.push_str("\r\n");
        req.push_str(payload);
        tcp.write_all(req.as_bytes()).await.unwrap();
        let mut reply = Vec::new();
        tcp.read_to_end(&mut reply).await.unwrap();
        let text = String::from_utf8_lossy(&reply);
        let (head, rest) = text.split_once("\r\n\r\n").unwrap();
        let status: u16 = head
            .lines()
            .next()
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        let json: Value = serde_json::from_str(rest.trim()).unwrap_or(Value::Null);
        (status, json)
    }

    #[tokio::test]
    async fn admin_http_api_auth_overview_and_room_controls_work() {
        let addr = spawn_server_with_admin(Some("kopi-sanger")).await;

        // Tanpa token ditolak 401
        let (st, _) = http_json(addr, "GET", "/api/admin/overview", None, None).await;
        assert_eq!(st, 401);

        // Login salah -> 401, login benar -> 200 + token
        let (st, _) = http_json(
            addr,
            "POST",
            "/api/admin/login",
            None,
            Some(r#"{"password":"salah"}"#),
        )
        .await;
        assert_eq!(st, 401);

        let (st, login) = http_json(
            addr,
            "POST",
            "/api/admin/login",
            None,
            Some(r#"{"password":"kopi-sanger"}"#),
        )
        .await;
        assert_eq!(st, 200);
        let token = login["token"].as_str().unwrap();

        // Buat 1 room lewat WebSocket
        let mut host = Client::connect(addr).await;
        host.send(json!({"type": "create_room", "name": "Cut Nyak", "max_players": 4}))
            .await;
        let joined = host.wait_for("joined", |m| m["type"] == "joined").await;
        let code = joined["room_code"].as_str().unwrap();

        // Cek overview admin
        let (st, ov) = http_json(addr, "GET", "/api/admin/overview", Some(token), None).await;
        assert_eq!(st, 200);
        assert_eq!(ov["active_rooms"], 1);
        assert_eq!(ov["online_players"], 1);
        assert_eq!(ov["rooms"][0]["code"], code);
        assert_eq!(ov["env_label"], "preview");

        // Tutup room dari admin -> klien menerima `removed` dan active_rooms menjadi 0
        let (st, _) = http_json(
            addr,
            "POST",
            &format!("/api/admin/rooms/{code}/close"),
            Some(token),
            Some(r#"{"reason":"Mau update"}"#),
        )
        .await;
        assert_eq!(st, 200);
        let removed = host.wait_for("removed", |m| m["type"] == "removed").await;
        assert_eq!(removed["message"], "Mau update");

        let (st, ov2) = http_json(addr, "GET", "/api/admin/overview", Some(token), None).await;
        assert_eq!(st, 200);
        assert_eq!(ov2["active_rooms"], 0);
    }

    #[tokio::test]
    async fn friend_who_comes_late_watches_instead_of_being_turned_away() {
        let addr = spawn_server().await;
        let mut host = Client::connect(addr).await;
        host.send(json!({"type": "create_room", "name": "Host"})).await;
        let code = host.wait_for("joined", |m| m["type"] == "joined").await["room_code"].clone();
        host.send(json!({"type": "add_bot"})).await;
        host.send(json!({"type": "start_game"})).await;
        host.wait_for("game mulai", |m| m["state"]["round_number"] == 1).await;

        let mut late = Client::connect(addr).await;
        late.send(json!({"type": "join_room", "room_code": code, "name": "Cut"})).await;
        let joined = late.wait_for("joined", |m| m["type"] == "joined").await;
        assert!(joined["player_id"].is_null());
        assert_eq!(joined["spectator_id"], 1);

        late.send(json!({"type": "roll_dice"})).await;
        late.wait_for("aksi ditolak", |m| m["message"].as_str().is_some_and(|t| t.contains("menonton"))).await;
        late.send(json!({"type": "chat", "text": "semangat"})).await;
        host.wait_for("chat penonton", |m| m["chat"][0]["sender"] == "Cut (penonton)").await;

        late.send(json!({"type": "leave_room"})).await;
        host.wait_for("penonton keluar", |m| {
            m["type"] == "state" && m["spectators"].as_array().unwrap().is_empty()
        })
        .await;
    }

    #[tokio::test]
    async fn stale_session_is_told_to_go_back_to_the_landing_page() {
        let addr = spawn_server().await;
        let mut c = Client::connect(addr).await;
        c.send(json!({"type": "join_room", "room_code": "ZZZZZ", "name": "x", "token": "lama"}))
            .await;
        c.wait_for("removed", |m| m["type"] == "removed").await;
    }

    #[tokio::test]
    async fn security_headers_are_sent_on_http_responses() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let addr = spawn_server().await;
        for path in ["/", "/api/info"] {
            let mut tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
            let req = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
            tcp.write_all(req.as_bytes()).await.unwrap();
            let mut reply = Vec::new();
            tcp.read_to_end(&mut reply).await.unwrap();
            let raw = String::from_utf8_lossy(&reply);
            let head = raw.split("\r\n\r\n").next().unwrap().to_lowercase();
            assert!(head.contains("content-security-policy:"), "{path}: {head}");
            assert!(
                head.contains("x-content-type-options: nosniff"),
                "{path}: {head}"
            );
            assert!(head.contains("x-frame-options: deny"), "{path}: {head}");
            assert!(
                head.contains("referrer-policy: no-referrer"),
                "{path}: {head}"
            );
        }
    }

    #[tokio::test]
    async fn websocket_rejects_cross_origin_and_allows_same_origin() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        // Tanpa Origin (klien non-browser / test)
        assert!(is_allowed_ws_origin(&HeaderMap::new()));

        // Cocok dengan Host (localhost, IP LAN, HTTPS default port 443)
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_static("localhost:3000"));
        h.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://localhost:3000"),
        );
        assert!(is_allowed_ws_origin(&h));

        let mut h_lan = HeaderMap::new();
        h_lan.insert(header::HOST, HeaderValue::from_static("192.168.1.10:3000"));
        h_lan.insert(
            header::ORIGIN,
            HeaderValue::from_static("http://192.168.1.10:3000"),
        );
        assert!(is_allowed_ws_origin(&h_lan));

        let mut h_tls = HeaderMap::new();
        h_tls.insert(header::HOST, HeaderValue::from_static("game.example"));
        h_tls.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://game.example:443"),
        );
        assert!(is_allowed_ws_origin(&h_tls));

        // Cocok dengan X-Forwarded-Host (reverse proxy NetBird)
        let mut h_proxy = HeaderMap::new();
        h_proxy.insert(header::HOST, HeaderValue::from_static("127.0.0.1:3000"));
        h_proxy.insert(
            "x-forwarded-host",
            HeaderValue::from_static("monopoli.example.services, internal"),
        );
        h_proxy.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://monopoli.example.services"),
        );
        assert!(is_allowed_ws_origin(&h_proxy));

        // Origin asing ditolak
        let mut h_evil = HeaderMap::new();
        h_evil.insert(header::HOST, HeaderValue::from_static("localhost:3000"));
        h_evil.insert(
            header::ORIGIN,
            HeaderValue::from_static("https://evil.example"),
        );
        assert!(!is_allowed_ws_origin(&h_evil));

        let addr = spawn_server().await;
        let mut tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req = format!(
            "GET /ws HTTP/1.1\r\nHost: {addr}\r\nOrigin: https://evil.example\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        tcp.write_all(req.as_bytes()).await.unwrap();
        let mut buf = [0u8; 1024];
        let n = tokio::time::timeout(Duration::from_secs(5), tcp.read(&mut buf))
            .await
            .expect("timeout membaca balasan 403 /ws")
            .unwrap();
        let head = String::from_utf8_lossy(&buf[..n]);
        assert!(head.starts_with("HTTP/1.1 403"), "{head}");
    }

    #[tokio::test]
    async fn websocket_rate_limits_room_creation_and_message_floods() {
        let addr = spawn_server().await;

        let mut creator = Client::connect(addr).await;
        for i in 0..CREATE_ROOM_LIMIT {
            creator
                .send(json!({"type": "create_room", "name": format!("Host {i}")}))
                .await;
            creator.wait_for("joined", |m| m["type"] == "joined").await;
        }
        creator
            .send(json!({"type": "create_room", "name": "Host spam"}))
            .await;
        let err = creator.wait_for("error", |m| m["type"] == "error").await;
        assert!(err["message"]
            .as_str()
            .is_some_and(|t| t.contains("Terlalu sering membuat room")));

        let mut flooder = Client::connect(addr).await;
        for _ in 0..(WS_MSG_LIMIT + 5) {
            flooder.send(json!({"type": "leave_room"})).await;
        }
        let flood_err = flooder.wait_for("error", |m| m["type"] == "error").await;
        assert!(flood_err["message"]
            .as_str()
            .is_some_and(|t| t.contains("Terlalu banyak permintaan")));
    }
}
