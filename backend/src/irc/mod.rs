//! IRC server gateway — maps Meshtastic mesh traffic to the IRC protocol.
//!
//! IRC clients (irssi, weechat, HexChat, etc.) connect on a configurable TCP port
//! and interact with the mesh as if it were an IRC network.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use sqlx::SqlitePool;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc};

use crate::api::types::WsEvent;
use crate::ble::BleCommand;
use crate::db;
use crate::models::Node;

const SERVER_NAME: &str = "meshboard";
const ONLINE_THRESHOLD_MINUTES: i64 = 30;

/// The IRC server that bridges IRC clients to the Meshtastic mesh.
pub struct IrcServer {
    port: u16,
    db: SqlitePool,
    broadcast_tx: broadcast::Sender<WsEvent>,
    ble_command_tx: mpsc::Sender<BleCommand>,
}

impl IrcServer {
    pub fn new(
        port: u16,
        db: SqlitePool,
        broadcast_tx: broadcast::Sender<WsEvent>,
        ble_command_tx: mpsc::Sender<BleCommand>,
    ) -> Self {
        Self {
            port,
            db,
            broadcast_tx,
            ble_command_tx,
        }
    }

    pub async fn run(self) {
        let addr = format!("0.0.0.0:{}", self.port);
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!("IRC server failed to bind on {}: {}", addr, e);
                return;
            }
        };
        tracing::info!("IRC server listening on {}", addr);

        let shared = Arc::new(SharedState {
            db: self.db,
            broadcast_tx: self.broadcast_tx,
            ble_command_tx: self.ble_command_tx,
        });

        loop {
            match listener.accept().await {
                Ok((stream, peer)) => {
                    tracing::info!("IRC client connected from {}", peer);
                    let state = Arc::clone(&shared);
                    tokio::spawn(async move {
                        if let Err(e) = handle_client(stream, state).await {
                            tracing::debug!("IRC client {} disconnected: {}", peer, e);
                        }
                    });
                }
                Err(e) => {
                    tracing::error!("IRC accept error: {}", e);
                }
            }
        }
    }
}

struct SharedState {
    db: SqlitePool,
    broadcast_tx: broadcast::Sender<WsEvent>,
    ble_command_tx: mpsc::Sender<BleCommand>,
}

// ---------------------------------------------------------------------------
// Nick helpers
// ---------------------------------------------------------------------------

fn sanitize_nick(name: &str) -> String {
    let s: String = name
        .replace(' ', "_")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if s.is_empty() {
        "unknown".to_string()
    } else {
        s
    }
}

fn nick_for_node(node: &Node) -> String {
    match &node.long_name {
        Some(name) if !name.is_empty() => sanitize_nick(name),
        _ => format!("node_{:08x}", node.node_num),
    }
}

fn ident_for_node(node: &Node) -> String {
    match &node.short_name {
        Some(name) if !name.is_empty() => sanitize_nick(name),
        _ => format!("{:08x}", node.node_num),
    }
}

/// Sanitize a channel name for IRC: lowercase, alphanumerics + `_`/`-` only.
fn sanitize_channel(name: &str) -> String {
    let s: String = name
        .to_ascii_lowercase()
        .replace(' ', "_")
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if s.is_empty() {
        "channel".to_string()
    } else {
        s
    }
}

/// Return the IRC channel name for an index, using the configured name if
/// known. The `#` prefix is included.
async fn channel_name(db: &SqlitePool, index: u32) -> String {
    let configured = db::channels::list_active(db).await.unwrap_or_default();
    let name = configured
        .iter()
        .find(|c| c.idx as u32 == index)
        .and_then(|c| c.name.as_deref());
    let display = db::messages::display_channel_name(index, name);
    format!("#{}", sanitize_channel(&display))
}

/// Parse an IRC channel name back to a mesh channel index by looking up
/// configured channels.
async fn channel_index(db: &SqlitePool, name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    let target = lower.strip_prefix('#').unwrap_or(&lower);
    // Look up configured channels
    let configured = db::channels::list_active(db).await.unwrap_or_default();
    for c in &configured {
        let display = db::messages::display_channel_name(c.idx as u32, c.name.as_deref());
        if sanitize_channel(&display) == target {
            return Some(c.idx as u32);
        }
    }
    // Fallback legacy names for pre-config state
    if target == "longfast" {
        return Some(0);
    }
    target.strip_prefix("channel-").and_then(|r| r.parse().ok())
}

/// Build a deduplicated nick map from the database. Returns (nick -> node_num) and (node_num -> nick).
async fn build_nick_maps(
    db: &SqlitePool,
) -> (HashMap<String, u32>, HashMap<u32, String>) {
    let nodes = db::nodes::get_nodes(db).await.unwrap_or_default();
    let mut nick_to_node: HashMap<String, u32> = HashMap::new();
    let mut node_to_nick: HashMap<u32, String> = HashMap::new();

    for node in &nodes {
        let base = nick_for_node(node);
        let mut candidate = base.clone();
        let mut suffix = 2u32;
        while nick_to_node.contains_key(&candidate) {
            candidate = format!("{}_{}", base, suffix);
            suffix += 1;
        }
        nick_to_node.insert(candidate.clone(), node.node_num);
        node_to_nick.insert(node.node_num, candidate);
    }

    (nick_to_node, node_to_nick)
}

fn is_node_online(node: &Node) -> bool {
    node.last_heard
        .map(|lh| {
            let ago = Utc::now() - lh;
            ago.num_minutes() < ONLINE_THRESHOLD_MINUTES
        })
        .unwrap_or(false)
}

/// Read the nicklist cleanup settings from the DB.
async fn load_nicklist_config(db: &SqlitePool) -> (bool, i64) {
    let enabled = db::settings::get_setting(db, "nicklist_cleanup_enabled")
        .await
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(true);
    let ttl_days = db::settings::get_setting(db, "nicklist_ttl_days")
        .await
        .ok()
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(14);
    (enabled, ttl_days)
}

/// Compute the set of nicks that should currently be visible in `channel`.
/// When cleanup is enabled, this is the set of nodes that have sent a text
/// message on the channel within `ttl_days`. When disabled, it falls back to
/// "all nodes heard recently" (device-level activity).
/// Read the most recent nicklist-reset timestamp. Set by CLEAN / the REST
/// cleanup trigger. Used as a floor on the writer-window cutoff so a reset
/// drops the visible nicklist to (near) zero until nodes write again.
async fn load_nicklist_reset_at(db: &SqlitePool) -> Option<chrono::DateTime<Utc>> {
    db::settings::get_setting(db, "nicklist_reset_at")
        .await
        .ok()
        .flatten()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
        .map(|dt| dt.with_timezone(&Utc))
}

async fn active_nicks_for_channel(
    db: &SqlitePool,
    channel: u32,
    node_to_nick: &HashMap<u32, String>,
) -> HashSet<String> {
    let (enabled, ttl_days) = load_nicklist_config(db).await;
    if enabled {
        // Mesh semantic: a node is "in" a channel only if it has written
        // text on that channel — secondary channels need a shared PSK and
        // we have no other proof of membership. Cutoff is the later of
        // (now - ttl_days) and the last manual nicklist reset.
        let ttl_cutoff = Utc::now() - chrono::Duration::days(ttl_days.max(0));
        let since = match load_nicklist_reset_at(db).await {
            Some(reset) if reset > ttl_cutoff => reset,
            _ => ttl_cutoff,
        };
        let writers = db::messages::recent_writers_for_channel(db, channel, since)
            .await
            .unwrap_or_default();
        writers
            .into_iter()
            .filter_map(|n| node_to_nick.get(&n).cloned())
            .collect()
    } else {
        // Cleanup disabled: fall back to "every node we've heard recently".
        let nodes = db::nodes::get_nodes(db).await.unwrap_or_default();
        nodes
            .iter()
            .filter(|n| is_node_online(n))
            .filter_map(|n| node_to_nick.get(&n.node_num).cloned())
            .collect()
    }
}

// ---------------------------------------------------------------------------
// IRC message formatting
// ---------------------------------------------------------------------------

fn server_numeric(numeric: &str, target: &str, params: &str) -> String {
    format!(":{} {} {} {}\r\n", SERVER_NAME, numeric, target, params)
}

// ---------------------------------------------------------------------------
// Client handler
// ---------------------------------------------------------------------------

async fn handle_client(
    stream: tokio::net::TcpStream,
    state: Arc<SharedState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();

    // --- Registration phase ---
    let mut client_nick: Option<String> = None;
    let mut client_user: Option<String> = None;
    let mut client_realname: Option<String> = None;
    let mut client_pass: Option<String> = None;

    // Read NICK, USER, and optionally PASS before proceeding.
    loop {
        let line = match lines.next_line().await? {
            Some(l) => l,
            None => return Ok(()), // Client disconnected during registration
        };
        let line = line.trim_end_matches('\r').to_string();
        tracing::debug!("IRC <- {}", line);

        if let Some(rest) = line.strip_prefix("PASS ") {
            // Strip optional leading ':'.
            client_pass = Some(rest.trim().trim_start_matches(':').to_string());
        } else if let Some(rest) = line.strip_prefix("NICK ") {
            client_nick = Some(rest.trim().to_string());
        } else if line.starts_with("USER ") {
            // USER <username> <mode> <unused> :<realname>
            let parts: Vec<&str> = line.splitn(5, ' ').collect();
            if parts.len() >= 2 {
                client_user = Some(parts[1].to_string());
            }
            if parts.len() >= 5 {
                client_realname = Some(parts[4].trim_start_matches(':').to_string());
            }
        } else if let Some(rest) = line.strip_prefix("CAP ") {
            // Handle capability negotiation (just ignore / end it).
            let cap_parts: Vec<&str> = rest.splitn(2, ' ').collect();
            if cap_parts.first() == Some(&"LS") {
                writer
                    .write_all(
                        format!(":{} CAP * LS :\r\n", SERVER_NAME).as_bytes(),
                    )
                    .await?;
            } else if cap_parts.first() == Some(&"END") {
                // done
            }
        } else if let Some(rest) = line.strip_prefix("PING ") {
            let token = rest.trim_start_matches(':');
            writer
                .write_all(format!(":{} PONG {} :{}\r\n", SERVER_NAME, SERVER_NAME, token).as_bytes())
                .await?;
        }

        if client_nick.is_some() && client_user.is_some() {
            break;
        }
    }

    let nick = client_nick.unwrap();
    let user = client_user.unwrap_or_else(|| nick.clone());
    let _realname = client_realname.unwrap_or_else(|| nick.clone());

    // Enforce PASS auth if the operator enabled it in settings. When the
    // token lookup succeeds we require the `send` scope (IRC is a chat
    // surface; read-only makes no sense here). Channel allow-lists are
    // enforced per-PRIVMSG below.
    let require_auth = db::settings::get_setting(&state.db, "irc_require_auth")
        .await
        .ok()
        .flatten()
        .map(|v| v == "true")
        .unwrap_or(false);

    let authed_token = match client_pass.as_deref() {
        Some(p) if !p.is_empty() => {
            match db::tokens::lookup_by_plaintext(&state.db, p).await {
                Ok(Some(t)) if t.has_scope("send") => {
                    let _ = db::tokens::touch_last_used(&state.db, t.id).await;
                    Some(t)
                }
                _ => None,
            }
        }
        _ => None,
    };

    if require_auth && authed_token.is_none() {
        // 464 ERR_PASSWDMISMATCH — the canonical IRC auth-failure numeric.
        let _ = writer
            .write_all(
                format!(
                    ":{} 464 {} :Password incorrect\r\n",
                    SERVER_NAME, nick
                )
                .as_bytes(),
            )
            .await;
        return Ok(());
    }

    // Try to find "our" node (the BLE-connected node). Use setting or fall back.
    let my_node_num: Option<u32> = db::settings::get_setting(&state.db, "my_node_num")
        .await
        .ok()
        .flatten()
        .and_then(|s| s.parse().ok());

    // Build nick maps
    let (mut nick_to_node, mut node_to_nick) = build_nick_maps(&state.db).await;

    // Determine the nick we'll actually use for this client.
    // If we know our node, use that node's nick. Otherwise use what the client sent.
    let my_nick = if let Some(num) = my_node_num {
        node_to_nick.get(&num).cloned().unwrap_or_else(|| nick.clone())
    } else {
        nick.clone()
    };

    // Send welcome numerics
    writer.write_all(server_numeric("001", &my_nick, &format!(":Welcome to the Meshtastic mesh, {}", my_nick)).as_bytes()).await?;
    writer.write_all(server_numeric("002", &my_nick, &format!(":Your host is {}, running meshboard", SERVER_NAME)).as_bytes()).await?;
    writer.write_all(server_numeric("003", &my_nick, ":This server was created just now").as_bytes()).await?;
    writer.write_all(server_numeric("004", &my_nick, &format!("{} meshboard-0.1 o o", SERVER_NAME)).as_bytes()).await?;
    // RPL_ISUPPORT — declare SAFELIST so clients won't refuse LIST.
    writer
        .write_all(
            server_numeric(
                "005",
                &my_nick,
                "CHANTYPES=# PREFIX=(o)@ CHANMODES=,,,t CASEMAPPING=ascii \
                 NETWORK=meshboard SAFELIST :are supported by this server",
            )
            .as_bytes(),
        )
        .await?;

    // Auto-join all active configured channels. Falls back to channel 0 if
    // the device config hasn't arrived yet.
    let active = db::channels::list_active(&state.db).await.unwrap_or_default();
    let auto_join_idx: Vec<u32> = if active.is_empty() {
        vec![0]
    } else {
        active.iter().map(|c| c.idx as u32).collect()
    };
    // Track joined channels by mesh index → display name actually sent to
    // the client. Indexing by idx (not name) means rename/auto-join-fallback
    // can't desync routing.
    let mut joined: HashMap<u32, String> = HashMap::new();
    let mut known_nicks: HashMap<u32, HashSet<String>> = HashMap::new();
    for idx in auto_join_idx {
        let chan = channel_name(&state.db, idx).await;
        let set = send_join(&mut writer, &my_nick, &user, &chan, &state.db, &node_to_nick).await?;
        known_nicks.insert(idx, set);
        joined.insert(idx, chan);
    }

    // packet_ids this client sent, so we can skip echoing them back as PRIVMSGs
    // (otherwise the IRC client would see its own message twice).
    let mut sent_packet_ids: HashSet<u32> = HashSet::new();

    // Subscribe to broadcast events
    let mut event_rx = state.broadcast_tx.subscribe();

    // Ping interval
    let mut ping_interval = tokio::time::interval(Duration::from_secs(60));
    ping_interval.tick().await; // consume the first immediate tick

    // Main loop
    loop {
        tokio::select! {
            line = lines.next_line() => {
                let line = match line? {
                    Some(l) => l,
                    None => break, // Client disconnected
                };
                let line = line.trim_end_matches('\r').to_string();
                if line.is_empty() {
                    continue;
                }
                tracing::debug!("IRC <- {}", line);

                // Parse IRC command
                let (cmd, params) = parse_irc_command(&line);
                match cmd.to_ascii_uppercase().as_str() {
                    "PING" => {
                        let token = params.trim_start_matches(':');
                        writer.write_all(format!(":{} PONG {} :{}\r\n", SERVER_NAME, SERVER_NAME, token).as_bytes()).await?;
                    }
                    "PONG" => {
                        // Client responded to our ping, all good.
                    }
                    "JOIN" => {
                        let raw = params
                            .split(',')
                            .next()
                            .unwrap_or("")
                            .split(' ')
                            .next()
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        if raw.is_empty() || !raw.starts_with('#') {
                            continue;
                        }
                        let Some(idx) = channel_index(&state.db, &raw).await else {
                            writer
                                .write_all(
                                    server_numeric(
                                        "403",
                                        &my_nick,
                                        &format!("{} :No such channel", raw),
                                    )
                                    .as_bytes(),
                                )
                                .await?;
                            continue;
                        };
                        if !joined.contains_key(&idx) {
                            let canonical = channel_name(&state.db, idx).await;
                            let set = send_join(&mut writer, &my_nick, &user, &canonical, &state.db, &node_to_nick).await?;
                            known_nicks.insert(idx, set);
                            joined.insert(idx, canonical);
                        }
                    }
                    "PART" => {
                        let chan = params.split(' ').next().unwrap_or("").trim().to_string();
                        if let Some(idx) = channel_index(&state.db, &chan).await {
                            if let Some(name) = joined.remove(&idx) {
                                known_nicks.remove(&idx);
                                writer.write_all(format!(":{}!{}@mesh PART {}\r\n", my_nick, user, name).as_bytes()).await?;
                            }
                        }
                    }
                    "CLEAN" => {
                        // User-invoked nicklist cleanup. Stamp the reset
                        // time so subsequent NAMES/LIST queries collapse to
                        // recent writers only, then broadcast so every
                        // connected IRC session prunes its session-local
                        // nick set.
                        let _ = db::settings::set_setting(
                            &state.db,
                            "nicklist_reset_at",
                            &Utc::now().to_rfc3339(),
                        )
                        .await;
                        let _ = state.broadcast_tx.send(WsEvent::NicklistCleanup);
                        writer.write_all(format!(":{} NOTICE {} :Nicklist cleanup triggered\r\n", SERVER_NAME, my_nick).as_bytes()).await?;
                    }
                    "PRIVMSG" => {
                        let (target, text) = split_first_param(&params);
                        let text = text.trim_start_matches(':').to_string();
                        if target.starts_with('#') {
                            // Channel message -> mesh broadcast
                            if let Some(ch_idx) = channel_index(&state.db, &target).await {
                                // Enforce this token's channel allow list, if any.
                                if let Some(tok) = &authed_token {
                                    if !tok.can_write_channel(ch_idx) {
                                        writer.write_all(format!(
                                            ":{} 404 {} {} :Cannot send to channel (token ACL)\r\n",
                                            SERVER_NAME, my_nick, target
                                        ).as_bytes()).await?;
                                        continue;
                                    }
                                }
                                match crate::outgoing::send_text_message(
                                    &state.db,
                                    &state.ble_command_tx,
                                    &state.broadcast_tx,
                                    text,
                                    ch_idx,
                                    0xFFFFFFFF,
                                )
                                .await
                                {
                                    Ok(pid) => { sent_packet_ids.insert(pid); }
                                    Err(e) => tracing::error!("IRC: failed to send channel message: {}", e),
                                }
                            }
                        } else {
                            // DM to a nick -> mesh DM
                            if let Some(&dest_node) = nick_to_node.get(&target) {
                                match crate::outgoing::send_text_message(
                                    &state.db,
                                    &state.ble_command_tx,
                                    &state.broadcast_tx,
                                    text,
                                    0,
                                    dest_node,
                                )
                                .await
                                {
                                    Ok(pid) => { sent_packet_ids.insert(pid); }
                                    Err(e) => tracing::error!("IRC: failed to send DM: {}", e),
                                }
                            } else {
                                writer.write_all(server_numeric("401", &my_nick, &format!("{} :No such nick", target)).as_bytes()).await?;
                            }
                        }
                    }
                    "NAMES" => {
                        let chan = params.split(' ').next().unwrap_or("").trim();
                        if !chan.is_empty() {
                            let set = send_names(&mut writer, &my_nick, chan, &state.db, &node_to_nick).await?;
                            if let Some(idx) = channel_index(&state.db, chan).await {
                                known_nicks.insert(idx, set);
                            }
                        }
                    }
                    "WHO" => {
                        let chan = params.split(' ').next().unwrap_or("").trim();
                        if !chan.is_empty() {
                            send_who(&mut writer, &my_nick, chan, &state.db, &node_to_nick).await?;
                        }
                    }
                    "WHOIS" => {
                        let target_nick = params.split(' ').next().unwrap_or("").trim();
                        send_whois(&mut writer, &my_nick, target_nick, &state.db, &nick_to_node).await?;
                    }
                    "LIST" => {
                        // RPL_LISTSTART
                        writer
                            .write_all(
                                server_numeric("321", &my_nick, "Channel :Users  Name")
                                    .as_bytes(),
                            )
                            .await?;
                        let active = db::channels::list_active(&state.db)
                            .await
                            .unwrap_or_default();
                        for c in &active {
                            let chan = channel_name(&state.db, c.idx as u32).await;
                            let nicks = active_nicks_for_channel(
                                &state.db,
                                c.idx as u32,
                                &node_to_nick,
                            )
                            .await;
                            // Plus our own client nick (always present).
                            let user_count = nicks.len() + if nicks.contains(&my_nick) { 0 } else { 1 };
                            writer
                                .write_all(
                                    server_numeric(
                                        "322",
                                        &my_nick,
                                        &format!(
                                            "{} {} :Meshtastic mesh channel",
                                            chan, user_count
                                        ),
                                    )
                                    .as_bytes(),
                                )
                                .await?;
                        }
                        writer
                            .write_all(
                                server_numeric("323", &my_nick, ":End of /LIST").as_bytes(),
                            )
                            .await?;
                    }
                    "NICK" => {
                        // Silently accept but we won't change the nick.
                    }
                    "MODE" => {
                        // Silently accept MODE queries. Send a basic reply for channel modes.
                        let mode_target = params.split(' ').next().unwrap_or("").trim();
                        if mode_target.starts_with('#') {
                            writer.write_all(server_numeric("324", &my_nick, &format!("{} +", mode_target)).as_bytes()).await?;
                        }
                    }
                    "QUIT" => {
                        tracing::debug!("IRC client sent QUIT");
                        break;
                    }
                    "CAP" => {
                        // Handle cap negotiation during connected phase too
                        let cap_parts: Vec<&str> = params.splitn(2, ' ').collect();
                        if cap_parts.first() == Some(&"LS") {
                            writer.write_all(format!(":{} CAP * LS :\r\n", SERVER_NAME).as_bytes()).await?;
                        }
                    }
                    _ => {
                        tracing::debug!("IRC: unhandled command: {}", cmd);
                        writer.write_all(server_numeric("421", &my_nick, &format!("{} :Unknown command", cmd)).as_bytes()).await?;
                    }
                }
            }
            event = event_rx.recv() => {
                match event {
                    Ok(WsEvent::NewMessage(msg)) => {
                        // Skip the echo of messages this particular IRC client
                        // just sent (the client already rendered them locally).
                        // Self-node messages from other sources (the web UI or
                        // another IRC client) should still be forwarded.
                        if sent_packet_ids.remove(&msg.packet_id) {
                            continue;
                        }

                        // Direct messages (to_node != broadcast) route as IRC
                        // PRIVMSG between users, never into a channel. A DM is
                        // visible to the IRC client only when it involves our
                        // own node — as sender (we sent from web UI / another
                        // IRC client) or receiver.
                        const BROADCAST: u32 = 0xFFFFFFFF;
                        if msg.to_node != BROADCAST {
                            let me = my_node_num;
                            let is_outgoing_from_us = me == Some(msg.from_node);
                            let is_incoming_to_us = me == Some(msg.to_node);
                            if !is_outgoing_from_us && !is_incoming_to_us {
                                // DM between other nodes — not ours to see.
                                continue;
                            }
                            let peer_node = if is_outgoing_from_us {
                                msg.to_node
                            } else {
                                msg.from_node
                            };
                            let peer_nick = node_to_nick.get(&peer_node)
                                .cloned()
                                .unwrap_or_else(|| format!("node_{:08x}", peer_node));
                            let peer_ident = ident_from_node_num(&state.db, peer_node).await;
                            if is_outgoing_from_us {
                                // Echo our own DM so the IRC client sees what
                                // another client (web UI) sent as us.
                                writer.write_all(format!(
                                    ":{}!{}@mesh PRIVMSG {} :{}\r\n",
                                    my_nick, my_nick, peer_nick, msg.text
                                ).as_bytes()).await?;
                            } else {
                                writer.write_all(format!(
                                    ":{}!{}@mesh PRIVMSG {} :{}\r\n",
                                    peer_nick, peer_ident, my_nick, msg.text
                                ).as_bytes()).await?;
                            }
                            continue;
                        }

                        let Some(chan) = joined.get(&msg.channel).cloned() else {
                            continue;
                        };
                        let sender_nick = node_to_nick.get(&msg.from_node)
                            .cloned()
                            .unwrap_or_else(|| format!("node_{:08x}", msg.from_node));
                        let sender_ident = ident_from_node_num(&state.db, msg.from_node).await;

                        // If the writer isn't currently in this channel's
                        // visible nicklist, emit a JOIN first so the client
                        // adds them before the PRIVMSG appears.
                        let set = known_nicks.entry(msg.channel).or_default();
                        if !set.contains(&sender_nick) {
                            writer.write_all(format!(
                                ":{}!{}@mesh JOIN {}\r\n",
                                sender_nick, sender_ident, chan
                            ).as_bytes()).await?;
                            set.insert(sender_nick.clone());
                        }

                        writer.write_all(format!(
                            ":{}!{}@mesh PRIVMSG {} :{}\r\n",
                            sender_nick, sender_ident, chan, msg.text
                        ).as_bytes()).await?;
                    }
                    Ok(WsEvent::NicklistCleanup) => {
                        let snapshot: Vec<(u32, String)> = joined
                            .iter()
                            .map(|(i, n)| (*i, n.clone()))
                            .collect();
                        for (idx, chan) in snapshot {
                            let desired =
                                active_nicks_for_channel(&state.db, idx, &node_to_nick).await;
                            let known = known_nicks.entry(idx).or_default();
                            let stale: Vec<String> = known.difference(&desired).cloned().collect();
                            for nk in stale {
                                let ident = match nick_to_node.get(&nk) {
                                    Some(&nn) => ident_from_node_num(&state.db, nn).await,
                                    None => nk.clone(),
                                };
                                writer.write_all(format!(
                                    ":{}!{}@mesh PART {} :nicklist cleanup\r\n",
                                    nk, ident, chan
                                ).as_bytes()).await?;
                                known.remove(&nk);
                            }
                        }
                    }
                    Ok(WsEvent::NodeUpdate(node)) => {
                        let new_nick = nick_for_node(&node);
                        let old_nick = node_to_nick.get(&node.node_num).cloned();

                        // Update maps
                        if let Some(ref old) = old_nick {
                            nick_to_node.remove(old);
                        }
                        // Deduplicate
                        let mut candidate = new_nick.clone();
                        let mut suffix = 2u32;
                        while nick_to_node.contains_key(&candidate) && nick_to_node.get(&candidate) != Some(&node.node_num) {
                            candidate = format!("{}_{}", new_nick, suffix);
                            suffix += 1;
                        }
                        nick_to_node.insert(candidate.clone(), node.node_num);
                        node_to_nick.insert(node.node_num, candidate.clone());

                        // Nodes are no longer auto-joined into every channel
                        // on NodeUpdate. They appear in a channel's nicklist
                        // only when they actually write there (see the JOIN
                        // emitted from the NewMessage handler).
                    }
                    Ok(_) => {
                        // Telemetry, connection status — ignore for IRC.
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!("IRC client lagged, skipped {} events", n);
                    }
                    Err(broadcast::error::RecvError::Closed) => {
                        tracing::info!("Broadcast channel closed, stopping IRC client");
                        break;
                    }
                }
            }
            _ = ping_interval.tick() => {
                writer.write_all(format!("PING :{}\r\n", SERVER_NAME).as_bytes()).await?;
            }
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// IRC protocol helpers
// ---------------------------------------------------------------------------

fn parse_irc_command(line: &str) -> (String, String) {
    // Skip prefix if present (shouldn't be from client, but handle it)
    let line = if line.starts_with(':') {
        line.splitn(2, ' ').nth(1).unwrap_or("")
    } else {
        line
    };
    let (cmd, params) = match line.split_once(' ') {
        Some((c, p)) => (c.to_string(), p.to_string()),
        None => (line.to_string(), String::new()),
    };
    (cmd, params)
}

fn split_first_param(s: &str) -> (String, String) {
    match s.split_once(' ') {
        Some((a, b)) => (a.to_string(), b.to_string()),
        None => (s.to_string(), String::new()),
    }
}

async fn send_join(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    nick: &str,
    user: &str,
    channel: &str,
    db: &SqlitePool,
    node_to_nick: &HashMap<u32, String>,
) -> Result<HashSet<String>, Box<dyn std::error::Error + Send + Sync>> {
    // JOIN confirmation
    writer
        .write_all(format!(":{}!{}@mesh JOIN {}\r\n", nick, user, channel).as_bytes())
        .await?;

    // RPL_TOPIC 332
    writer
        .write_all(
            server_numeric(
                "332",
                nick,
                &format!("{} :Meshtastic mesh channel", channel),
            )
            .as_bytes(),
        )
        .await?;

    // Send NAMES and return the set that was sent so the caller can track it.
    send_names(writer, nick, channel, db, node_to_nick).await
}

async fn send_names(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    nick: &str,
    channel: &str,
    db: &SqlitePool,
    node_to_nick: &HashMap<u32, String>,
) -> Result<HashSet<String>, Box<dyn std::error::Error + Send + Sync>> {
    // Resolve the mesh channel index for this IRC channel name so we can
    // compute recent writers. If the channel isn't known yet, fall back to
    // the "heard recently" set.
    let ch_idx = channel_index(db, channel).await;
    let mut name_set: HashSet<String> = match ch_idx {
        Some(idx) => active_nicks_for_channel(db, idx, node_to_nick).await,
        None => {
            let nodes = db::nodes::get_nodes(db).await.unwrap_or_default();
            nodes
                .iter()
                .filter(|n| is_node_online(n))
                .filter_map(|n| node_to_nick.get(&n.node_num).cloned())
                .collect()
        }
    };
    // The connected client itself is always present in the channel.
    name_set.insert(nick.to_string());
    let mut names: Vec<String> = name_set.iter().cloned().collect();
    names.sort();

    // RPL_NAMREPLY 353 — split into multiple lines if too long (max ~400 chars of nicks per line)
    let mut batch = String::new();
    for name in &names {
        if batch.len() + name.len() + 1 > 400 {
            writer
                .write_all(
                    server_numeric("353", nick, &format!("= {} :{}", channel, batch))
                        .as_bytes(),
                )
                .await?;
            batch.clear();
        }
        if !batch.is_empty() {
            batch.push(' ');
        }
        batch.push_str(name);
    }
    if !batch.is_empty() {
        writer
            .write_all(
                server_numeric("353", nick, &format!("= {} :{}", channel, batch))
                    .as_bytes(),
            )
            .await?;
    }

    // RPL_ENDOFNAMES 366
    writer
        .write_all(
            server_numeric("366", nick, &format!("{} :End of /NAMES list", channel))
                .as_bytes(),
        )
        .await?;

    Ok(name_set)
}

async fn send_who(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    nick: &str,
    channel: &str,
    db: &SqlitePool,
    node_to_nick: &HashMap<u32, String>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let nodes = db::nodes::get_nodes(db).await.unwrap_or_default();

    for node in &nodes {
        if !is_node_online(&node) {
            continue;
        }
        let n = match node_to_nick.get(&node.node_num) {
            Some(n) => n.clone(),
            None => continue,
        };
        let ident = ident_for_node(&node);
        let realname = node
            .long_name
            .as_deref()
            .unwrap_or("Meshtastic Node");
        // RPL_WHOREPLY 352: <channel> <user> <host> <server> <nick> <H|G> :<hopcount> <realname>
        writer
            .write_all(
                server_numeric(
                    "352",
                    nick,
                    &format!(
                        "{} {} mesh {} {} H :0 {}",
                        channel, ident, SERVER_NAME, n, realname
                    ),
                )
                .as_bytes(),
            )
            .await?;
    }

    // RPL_ENDOFWHO 315
    writer
        .write_all(
            server_numeric("315", nick, &format!("{} :End of /WHO list", channel))
                .as_bytes(),
        )
        .await?;

    Ok(())
}

async fn send_whois(
    writer: &mut tokio::net::tcp::OwnedWriteHalf,
    nick: &str,
    target_nick: &str,
    db: &SqlitePool,
    nick_to_node: &HashMap<String, u32>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    if let Some(&node_num) = nick_to_node.get(target_nick) {
        if let Ok(Some(node)) = db::nodes::get_node(db, node_num).await {
            let ident = ident_for_node(&node);
            let realname = node.long_name.as_deref().unwrap_or("Meshtastic Node");
            // RPL_WHOISUSER 311
            writer
                .write_all(
                    server_numeric(
                        "311",
                        nick,
                        &format!("{} {} mesh * :{}", target_nick, ident, realname),
                    )
                    .as_bytes(),
                )
                .await?;
        }
    } else {
        writer
            .write_all(
                server_numeric("401", nick, &format!("{} :No such nick", target_nick))
                    .as_bytes(),
            )
            .await?;
    }

    // RPL_ENDOFWHOIS 318
    writer
        .write_all(
            server_numeric("318", nick, &format!("{} :End of /WHOIS list", target_nick))
                .as_bytes(),
        )
        .await?;

    Ok(())
}

async fn ident_from_node_num(db: &SqlitePool, node_num: u32) -> String {
    match db::nodes::get_node(db, node_num).await {
        Ok(Some(node)) => ident_for_node(&node),
        _ => format!("{:08x}", node_num),
    }
}

