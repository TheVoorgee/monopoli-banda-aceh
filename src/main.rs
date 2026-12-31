mod board;
mod bot;
mod cards;
mod game;
mod room;

use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::header;
use axum::response::{Html, IntoResponse, Json};
use axum::routing::get;
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use tokio::sync::{mpsc, Mutex};
use uuid::Uuid;

use crate::room::{ensure_bot_runner, ClientMsg, Room, RoomManager, ServerMsg};

const INDEX_HTML: &str = include_str!("../web/index.html");
const STYLES_CSS: &str = include_str!("../web/styles.css");
const APP_JS: &str = include_str!("../web/app.js");

#[derive(Clone)]
struct AppState {
    manager: RoomManager,
    port: u16,
    lan_ip: Option<String>,
}

#[derive(Serialize)]
struct ServerInfo {
    name: &'static str,
    port: u16,
    lan_url: Option<String>,
    local_url: String,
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

    let lan_ip = detect_lan_ip();
    let state = AppState {
        manager: RoomManager::default(),
        port,
        lan_ip: lan_ip.clone(),
    };

    let app = Router::new()
        .route("/", get(serve_index))
        .route("/styles.css", get(serve_css))
        .route("/app.js", get(serve_js))
        .route("/api/info", get(serve_info))
        .route("/api/board", get(serve_board))
        .route("/ws", get(ws_handler))
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    println!("====================================================");
    println!("  MONOPOLI BANDA ACEH — Server Rust Siap Dimainkan");
    println!("====================================================");
    println!("  Lokal : http://localhost:{port}");
    if let Some(ip) = &lan_ip {
        println!("  LAN   : http://{ip}:{port}  (bagikan ke teman 1 Wi-Fi)");
    }
    println!("====================================================");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Gagal bind port server");
    axum::serve(listener, app)
        .await
        .expect("Server Axum berhenti karena error");
}

async fn serve_index() -> Html<&'static str> {
    Html(INDEX_HTML)
}

async fn serve_css() -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], STYLES_CSS)
}

async fn serve_js() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "application/javascript; charset=utf-8",
        )],
        APP_JS,
    )
}

async fn serve_info(State(st): State<AppState>) -> Json<ServerInfo> {
    let lan_url = st
        .lan_ip
        .as_ref()
        .map(|ip| format!("http://{ip}:{}", st.port));
    Json(ServerInfo {
        name: "Monopoli Banda Aceh",
        port: st.port,
        lan_url,
        local_url: format!("http://localhost:{}", st.port),
    })
}

async fn serve_board() -> Json<Vec<board::TileDef>> {
    Json(board::build_board())
}

async fn ws_handler(ws: WebSocketUpgrade, State(st): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, st))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();

    let write_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if ws_tx.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    let conn_id = Uuid::new_v4();
    let mut active_room: Option<(Arc<Mutex<Room>>, usize)> = None;

    while let Some(Ok(frame)) = ws_rx.next().await {
        let Message::Text(raw) = frame else {
            if matches!(frame, Message::Close(_)) {
                break;
            }
            continue;
        };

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
                if let Some((old_room, old_pid)) = active_room.take() {
                    let mut r = old_room.lock().await;
                    r.detach_client(old_pid, conn_id);
                    r.broadcast_state();
                }
                let (code, pid, token, room_arc) = state
                    .manager
                    .create_room(name, max_players.unwrap_or(4), conn_id, out_tx.clone())
                    .await;
                send_msg(
                    &out_tx,
                    &ServerMsg::Joined {
                        room_code: code,
                        player_id: pid,
                        token,
                    },
                );
                {
                    let r = room_arc.lock().await;
                    r.broadcast_state();
                }
                active_room = Some((room_arc, pid));
            }
            ClientMsg::JoinRoom {
                room_code,
                name,
                token,
            } => {
                if let Some((old_room, old_pid)) = active_room.take() {
                    let mut r = old_room.lock().await;
                    r.detach_client(old_pid, conn_id);
                    r.broadcast_state();
                }
                match state
                    .manager
                    .join_room(&room_code, name, token, conn_id, out_tx.clone())
                    .await
                {
                    Ok((code, pid, tok, room_arc)) => {
                        send_msg(
                            &out_tx,
                            &ServerMsg::Joined {
                                room_code: code,
                                player_id: pid,
                                token: tok,
                            },
                        );
                        {
                            let r = room_arc.lock().await;
                            r.broadcast_state();
                        }
                        active_room = Some((room_arc, pid));
                    }
                    Err(err) => send_error(&out_tx, err),
                }
            }
            action => {
                let Some((room_arc, pid)) = active_room.as_ref() else {
                    send_error(&out_tx, "Bergabung atau buat room terlebih dahulu.".into());
                    continue;
                };
                let pid = *pid;
                let mut should_start_bots = false;
                let result: Result<(), String> = {
                    let mut r = room_arc.lock().await;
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
                        ClientMsg::RemoveBot { bot_id } => r.game.remove_bot(pid, bot_id),
                        ClientMsg::StartGame => {
                            let ok = r.game.start_game(pid);
                            if ok.is_ok() {
                                should_start_bots = true;
                            }
                            ok
                        }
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
                        } => r
                            .game
                            .propose_trade(
                                pid,
                                to_player,
                                offer_cash,
                                offer_tiles,
                                offer_jail_cards,
                                request_cash,
                                request_tiles,
                                request_jail_cards,
                            )
                            .map(|_| ()),
                        ClientMsg::RespondTrade { trade_id, accept } => {
                            r.game.respond_trade(pid, trade_id, accept)
                        }
                        ClientMsg::Chat { text } => {
                            r.add_chat(pid, text);
                            Ok(())
                        }
                        ClientMsg::CreateRoom { .. } | ClientMsg::JoinRoom { .. } => unreachable!(),
                    };
                    if res.is_ok() {
                        r.broadcast_state();
                    }
                    res
                };

                if let Err(err) = result {
                    send_error(&out_tx, err);
                } else if should_start_bots {
                    ensure_bot_runner(room_arc.clone());
                }
            }
        }
    }

    if let Some((room_arc, pid)) = active_room {
        let mut r = room_arc.lock().await;
        r.detach_client(pid, conn_id);
        r.broadcast_state();
    }
    write_task.abort();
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
