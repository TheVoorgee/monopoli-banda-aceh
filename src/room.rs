use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use rand::Rng;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, Mutex, RwLock};
use uuid::Uuid;

use crate::bot;
use crate::game::{GameState, TurnPhase};

const ROOM_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: u64,
    pub sender: String,
    pub color: String,
    pub text: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    CreateRoom {
        name: String,
        max_players: Option<usize>,
    },
    JoinRoom {
        room_code: String,
        name: String,
        token: Option<String>,
    },
    AddBot {
        name: Option<String>,
    },
    RemoveBot {
        bot_id: usize,
    },
    StartGame,
    RollDice,
    PayJailBail,
    UseJailCard,
    BuyProperty,
    StartAuction,
    PlaceBid {
        amount: i64,
    },
    PassAuction,
    BuildHouse {
        tile_id: usize,
    },
    SellHouse {
        tile_id: usize,
    },
    Mortgage {
        tile_id: usize,
    },
    Unmortgage {
        tile_id: usize,
    },
    PayDebt,
    DeclareBankruptcy,
    EndTurn,
    ResolveCardChoice {
        target_id: usize,
    },
    RespondTax {
        use_waiver: bool,
    },
    ProposeTrade {
        to_player: usize,
        offer_cash: i64,
        offer_tiles: Vec<usize>,
        offer_jail_cards: u8,
        request_cash: i64,
        request_tiles: Vec<usize>,
        request_jail_cards: u8,
    },
    RespondTrade {
        trade_id: u64,
        accept: bool,
    },
    Chat {
        text: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Joined {
        room_code: String,
        player_id: usize,
        token: String,
    },
    State {
        room_code: String,
        state: GameState,
        chat: Vec<ChatMessage>,
    },
    Error {
        message: String,
    },
}

pub type ClientTx = mpsc::UnboundedSender<String>;

pub struct Room {
    pub code: String,
    pub game: GameState,
    pub tokens: HashMap<String, usize>,
    pub clients: HashMap<usize, (Uuid, ClientTx)>,
    pub chat: Vec<ChatMessage>,
    next_chat_id: u64,
    bot_runner_active: bool,
}

impl Room {
    pub fn new(code: String, host_name: String, max_players: usize) -> (Self, String) {
        let game = GameState::new_lobby(host_name, max_players);
        let token = Uuid::new_v4().to_string();
        let mut tokens = HashMap::new();
        tokens.insert(token.clone(), 0);
        let room = Self {
            code,
            game,
            tokens,
            clients: HashMap::new(),
            chat: Vec::new(),
            next_chat_id: 1,
            bot_runner_active: false,
        };
        (room, token)
    }

    pub fn attach_client(&mut self, player_id: usize, conn_id: Uuid, tx: ClientTx) {
        self.clients.insert(player_id, (conn_id, tx));
        if let Some(p) = self.game.players.get_mut(player_id) {
            p.connected = true;
        }
    }

    pub fn detach_client(&mut self, player_id: usize, conn_id: Uuid) {
        if let Some((existing_id, _)) = self.clients.get(&player_id) {
            if *existing_id == conn_id {
                self.clients.remove(&player_id);
                if let Some(p) = self.game.players.get_mut(player_id) {
                    p.connected = false;
                }
            }
        }
    }

    pub fn add_chat(&mut self, player_id: usize, text: String) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let clean: String = trimmed.chars().take(180).collect();
        let (sender, color) = self
            .game
            .players
            .get(player_id)
            .map(|p| (p.name.clone(), p.color.clone()))
            .unwrap_or_else(|| ("Pemain".into(), "#059669".into()));
        let msg = ChatMessage {
            id: self.next_chat_id,
            sender,
            color,
            text: clean,
        };
        self.next_chat_id += 1;
        self.chat.push(msg);
        if self.chat.len() > 60 {
            let drain = self.chat.len() - 60;
            self.chat.drain(0..drain);
        }
    }

    pub fn broadcast_state(&self) {
        let payload = ServerMsg::State {
            room_code: self.code.clone(),
            state: self.game.clone(),
            chat: self.chat.clone(),
        };
        if let Ok(json) = serde_json::to_string(&payload) {
            for (_, tx) in self.clients.values() {
                let _ = tx.send(json.clone());
            }
        }
    }
}

#[derive(Clone, Default)]
pub struct RoomManager {
    pub rooms: Arc<RwLock<HashMap<String, Arc<Mutex<Room>>>>>,
}

impl RoomManager {
    pub async fn create_room(
        &self,
        host_name: String,
        max_players: usize,
        conn_id: Uuid,
        tx: ClientTx,
    ) -> (String, usize, String, Arc<Mutex<Room>>) {
        let mut rooms = self.rooms.write().await;
        let code = loop {
            let candidate = generate_room_code();
            if !rooms.contains_key(&candidate) {
                break candidate;
            }
        };
        let (mut room, token) = Room::new(code.clone(), host_name, max_players);
        room.attach_client(0, conn_id, tx);
        let arc_room = Arc::new(Mutex::new(room));
        rooms.insert(code.clone(), arc_room.clone());
        (code, 0, token, arc_room)
    }

    pub async fn join_room(
        &self,
        room_code: &str,
        name: String,
        token_opt: Option<String>,
        conn_id: Uuid,
        tx: ClientTx,
    ) -> Result<(String, usize, String, Arc<Mutex<Room>>), String> {
        let normalized = room_code.trim().to_uppercase();
        let arc_room = {
            let rooms = self.rooms.read().await;
            rooms
                .get(&normalized)
                .cloned()
                .ok_or_else(|| format!("Room '{normalized}' tidak ditemukan."))?
        };

        let mut room = arc_room.lock().await;
        // Cek reconnect dengan token
        if let Some(tok) = token_opt {
            if let Some(&pid) = room.tokens.get(&tok) {
                if pid < room.game.players.len() {
                    room.attach_client(pid, conn_id, tx);
                    return Ok((normalized, pid, tok, arc_room.clone()));
                }
            }
        }

        // Pemain baru bergabung
        let pid = room.game.add_player(name, false)?;
        let token = Uuid::new_v4().to_string();
        room.tokens.insert(token.clone(), pid);
        room.attach_client(pid, conn_id, tx);
        Ok((normalized, pid, token, arc_room.clone()))
    }
}

pub fn ensure_bot_runner(room_arc: Arc<Mutex<Room>>) {
    tokio::spawn(async move {
        {
            let mut r = room_arc.lock().await;
            if r.bot_runner_active {
                return;
            }
            r.bot_runner_active = true;
        }
        loop {
            tokio::time::sleep(Duration::from_millis(1450)).await;
            let mut r = room_arc.lock().await;
            if matches!(r.game.phase, TurnPhase::Lobby | TurnPhase::Finished { .. }) {
                r.bot_runner_active = false;
                break;
            }
            if bot::step_bot(&mut r.game) {
                r.broadcast_state();
            }
        }
    });
}

fn generate_room_code() -> String {
    let mut rng = rand::thread_rng();
    (0..5)
        .map(|_| {
            let idx = rng.gen_range(0..ROOM_ALPHABET.len());
            ROOM_ALPHABET[idx] as char
        })
        .collect()
}
