//! The network side: Telegram through `grammers`, on a tokio runtime in its own thread.
//!
//! The UI talks to it only through two channels: `Cmd` goes in, `Ev` comes out (via `app::Outbox`, which wakes the
//! window). Phone numbers, codes and passwords pass through here but are never logged.

use crate::config::Credentials;
use crate::model::{Chat, Folder, Kind, MediaInfo, MediaKind, Message};
use chebrium::app::Outbox;
use serde as _;
use tokio::sync::mpsc::UnboundedSender;

/// What the UI asks for.
pub enum Cmd {
    Phone(String),
    Code(String),
    /// ask Telegram to send the code again by the next method (SMS)
    Resend,
    Password(String),
    /// sign in by scanning a QR code with the phone instead of typing a code
    Qr,
    /// leave the QR screen: back to the phone number
    UsePhone,
    /// load the newest messages of a chat
    Open(i64),
    /// load messages older than `before`
    Older(i64, i32),
    /// chat, text, local id (negative) of the pending bubble
    Send(i64, String, i32),
    MarkRead(i64),
    SignOut,
    /// fetch the profile photo of a chat
    Avatar(i64),
    /// fetch the picture of a photo / sticker / video message: chat, message id
    Thumb(i64, i32),
}

/// What the network tells the UI.
pub enum Ev {
    /// the session needs a phone number
    NeedPhone,
    /// `sent`: how the code was delivered (`App`, `Sms`...); `next`: what a resend would use
    NeedCode { sent: String, next: Option<String> },
    NeedPassword(String),
    /// the link to show as a QR code (`tg://login?token=…`)
    Qr(String),
    Ready(String),
    Chats(Vec<Chat>),
    /// `older`: a page above what is shown
    History { chat: i64, msgs: Vec<Message>, older: bool },
    /// a live incoming (or outgoing, from another device) message
    Incoming { chat: i64, msg: Message },
    /// the server confirmed a message we sent
    Sent { chat: i64, msg: Message, local: i32 },
    /// a failure to show to the user; `fatal` returns to the login
    Error { text: String, login: bool },
    SendFailed { chat: i64, local: i32 },
    Offline(bool),
    /// the encoded profile photo of a chat (empty: it has none)
    Avatar { chat: i64, bytes: Vec<u8> },
    Thumb { chat: i64, msg: i32, bytes: Vec<u8> },
    /// the user's chat folders
    Folders(Vec<crate::model::Folder>),
}

// ---------------------------------------------------------------------------------------------------------------
// session storage

mod store {
    //! A `grammers` session kept in one JSON file (mode 0600: it holds the account's auth key). Everything lives in
    //! memory; changes that matter (new auth key, home DC) are written at once, the rest every few seconds.

    use grammers_session::types::{DcOption, PeerId, PeerInfo, UpdateState, UpdatesState};
    use grammers_session::{BoxFuture, Session, SessionData};
    use serde::{Deserialize, Serialize};
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::Mutex;

    #[derive(Serialize, Deserialize)]
    struct Saved {
        home_dc: i32,
        dcs: Vec<DcOption>,
        peers: Vec<PeerInfo>,
        updates: UpdatesState,
    }

    #[derive(Debug)]
    pub struct StoreError;
    impl std::fmt::Display for StoreError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("session lock poisoned")
        }
    }
    impl std::error::Error for StoreError {}

    pub struct FileSession {
        path: PathBuf,
        data: Mutex<SessionData>,
        dirty: Mutex<bool>,
    }

    impl FileSession {
        /// Read the session at `path`; a missing or unreadable file gives a fresh one.
        pub fn open(path: PathBuf) -> FileSession {
            let mut data = SessionData::default();
            if let Some(s) = std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Saved>(&b).ok()) {
                data.home_dc = s.home_dc;
                for dc in s.dcs {
                    data.dc_options.insert(dc.id, dc);
                }
                for p in s.peers {
                    data.peer_infos.insert(p.id(), p);
                }
                data.updates_state = s.updates;
            }
            FileSession { path, data: Mutex::new(data), dirty: Mutex::new(false) }
        }

        fn lock(&self) -> Result<std::sync::MutexGuard<'_, SessionData>, StoreError> {
            self.data.lock().map_err(|_| StoreError)
        }

        fn mark(&self) {
            if let Ok(mut d) = self.dirty.lock() {
                *d = true;
            }
        }

        /// Write the file when something changed since the last write.
        pub fn flush(&self) {
            let was = self.dirty.lock().map(|mut d| std::mem::replace(&mut *d, false)).unwrap_or(false);
            if was {
                self.write();
            }
        }

        fn write(&self) {
            let Ok(d) = self.data.lock() else { return };
            let saved = Saved { home_dc: d.home_dc, dcs: d.dc_options.values().cloned().collect(), peers: d.peer_infos.values().cloned().collect(), updates: d.updates_state.clone() };
            drop(d);
            let Ok(bytes) = serde_json::to_vec(&saved) else { return };
            if let Some(dir) = self.path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let tmp = self.path.with_extension("tmp");
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let ok = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).and_then(|mut f| f.write_all(&bytes)).is_ok();
            if ok {
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }

        /// Forget the account (sign-out): delete the file.
        pub fn wipe(&self) {
            let _ = std::fs::remove_file(&self.path);
        }
    }

    impl Session for FileSession {
        type Error = StoreError;

        fn home_dc_id(&self) -> Result<i32, StoreError> {
            Ok(self.lock()?.home_dc)
        }

        fn set_home_dc_id(&self, dc_id: i32) -> BoxFuture<'_, Result<(), StoreError>> {
            Box::pin(async move {
                self.lock()?.home_dc = dc_id;
                self.mark();
                self.flush();
                Ok(())
            })
        }

        fn dc_option(&self, dc_id: i32) -> Result<Option<DcOption>, StoreError> {
            Ok(self.lock()?.dc_options.get(&dc_id).cloned())
        }

        fn set_dc_option(&self, dc_option: &DcOption) -> BoxFuture<'_, Result<(), StoreError>> {
            let dc_option = dc_option.clone();
            Box::pin(async move {
                self.lock()?.dc_options.insert(dc_option.id, dc_option);
                self.mark();
                self.flush();
                Ok(())
            })
        }

        fn peer(&self, peer: PeerId) -> BoxFuture<'_, Result<Option<PeerInfo>, StoreError>> {
            Box::pin(async move { Ok(self.lock()?.peer_infos.get(&peer).cloned()) })
        }

        fn cache_peer(&self, peer: PeerInfo) -> BoxFuture<'_, Result<(), StoreError>> {
            Box::pin(async move {
                self.lock()?.peer_infos.entry(peer.id()).or_insert_with(|| peer.clone()).extend_info(&peer);
                self.mark();
                Ok(())
            })
        }

        fn updates_state(&self) -> BoxFuture<'_, Result<UpdatesState, StoreError>> {
            Box::pin(async move { Ok(self.lock()?.updates_state.clone()) })
        }

        fn set_update_state(&self, update: UpdateState) -> BoxFuture<'_, Result<(), StoreError>> {
            Box::pin(async move {
                let mut data = self.lock()?;
                match update {
                    UpdateState::All(s) => data.updates_state = s,
                    UpdateState::Primary { pts, date, seq } => {
                        data.updates_state.pts = pts;
                        data.updates_state.date = date;
                        data.updates_state.seq = seq;
                    }
                    UpdateState::Secondary { qts } => data.updates_state.qts = qts,
                    UpdateState::Channel { id, pts } => {
                        data.updates_state.channels.retain(|c| c.id != id);
                        data.updates_state.channels.push(grammers_session::types::ChannelState { id, pts });
                    }
                }
                drop(data);
                self.mark();
                Ok(())
            })
        }
    }

    #[allow(dead_code)]
    type _Unused = HashMap<(), ()>;
}

// ---------------------------------------------------------------------------------------------------------------
// the client

use grammers_client::message::Message as TgMessage;
use grammers_client::peer::Peer;
use grammers_client::sender::{SenderPool, UpdatesConfiguration};
use grammers_client::update::Update;
use grammers_client::client::{PasswordToken, QrPoll};
use grammers_client::{Client, SignInError};
use grammers_session::types::{PeerId, PeerRef};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedReceiver;

type Peers = Arc<Mutex<HashMap<i64, PeerRef>>>;
/// the full peers of the chat list (profile photos need them)
type PeerObjs = Arc<Mutex<HashMap<i64, Peer>>>;

fn chat_id(p: PeerId) -> i64 {
    p.bot_api_dialog_id().unwrap_or(0)
}

/// Placeholder text for messages without text (media, service messages).
fn describe(m: &TgMessage) -> String {
    let t = m.text();
    if !t.is_empty() {
        t.to_string()
    } else if let Some(info) = media_info(m) {
        match info.kind {
            MediaKind::Photo => "Photo".into(),
            MediaKind::Video => "Video".into(),
            MediaKind::Sticker => format!("{} Sticker", info.label).trim().to_string(),
            MediaKind::Voice => "Voice message".into(),
            MediaKind::File => if info.label.is_empty() { "File".into() } else { info.label },
            MediaKind::Other => "Attachment".into(),
        }
    } else if m.media().is_some() {
        "Attachment".into()
    } else {
        "Service message".into()
    }
}

/// The media of a message the UI can lay out; also remembered so that the picture can be fetched later.
fn media_info(m: &TgMessage) -> Option<MediaInfo> {
    use grammers_client::media::Media;
    let media = m.media()?;
    let info = match &media {
        Media::Photo(p) => {
            let (w, h) = p.thumbs().iter().filter_map(size_of_thumb).max_by_key(|(w, _)| *w).unwrap_or((320, 240));
            MediaInfo { kind: MediaKind::Photo, w, h, label: String::new() }
        }
        Media::Sticker(s) => MediaInfo { kind: MediaKind::Sticker, w: 512, h: 512, label: s.emoji().to_string() },
        Media::Document(d) => {
            let mime = d.mime_type().unwrap_or("");
            let (w, h) = d.resolution().map(|(w, h)| (w.max(1) as u32, h.max(1) as u32)).unwrap_or((320, 240));
            if mime.starts_with("video/") {
                MediaInfo { kind: MediaKind::Video, w, h, label: d.duration().map(|s| format!("{}:{:02}", s as u32 / 60, s as u32 % 60)).unwrap_or_default() }
            } else if mime.starts_with("audio/") && d.duration().is_some() && d.name().unwrap_or("").is_empty() {
                MediaInfo { kind: MediaKind::Voice, w: 0, h: 0, label: String::new() }
            } else if mime == "image/webp" || mime == "image/png" || mime == "image/jpeg" {
                MediaInfo { kind: MediaKind::Photo, w, h, label: String::new() }
            } else {
                MediaInfo { kind: MediaKind::File, w: 0, h: 0, label: d.name().unwrap_or("").to_string() }
            }
        }
        _ => MediaInfo { kind: MediaKind::Other, w: 0, h: 0, label: String::new() },
    };
    if matches!(info.kind, MediaKind::Photo | MediaKind::Sticker | MediaKind::Video) {
        let mut store = media_store().lock().unwrap();
        if store.len() > 3000 {
            store.clear();
        }
        store.insert((chat_id(m.peer_id()), m.id()), media);
    }
    Some(info)
}

fn size_of_thumb(t: &grammers_client::media::PhotoSize) -> Option<(u32, u32)> {
    use grammers_client::media::PhotoSize as P;
    match t {
        P::Size(s) => Some((s.width as u32, s.height as u32)),
        P::Progressive(s) => Some((s.width as u32, s.height as u32)),
        P::Cached(s) => Some((s.width as u32, s.height as u32)),
        _ => None,
    }
}

fn media_store() -> &'static Mutex<HashMap<(i64, i32), grammers_client::media::Media>> {
    static S: std::sync::OnceLock<Mutex<HashMap<(i64, i32), grammers_client::media::Media>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

fn convert(m: &TgMessage) -> Message {
    let media = media_info(m);
    // a picture shows itself; only its caption is text
    let visual = media.as_ref().is_some_and(|x| matches!(x.kind, MediaKind::Photo | MediaKind::Sticker | MediaKind::Video));
    Message {
        id: m.id(),
        out: m.outgoing(),
        text: if visual { m.text().to_string() } else { describe(m) },
        date: m.date().as_second(),
        sender: m.sender().and_then(|p| p.name()).unwrap_or_default().to_string(),
        sender_id: m.sender_id().map(chat_id).unwrap_or(0),
        pending: false,
        media,
        reply: m.reply_to_message_id(),
    }
}

/// The picture of a media message (photo size, sticker file or video poster), from the disk cache or downloaded.
async fn thumb_bytes(client: &Client, chat: i64, msg: i32) -> Vec<u8> {
    use grammers_client::media::Media;
    static GATE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
    let path = crate::config::data_dir().join("thumbs").join(format!("{chat}_{msg}.img"));
    if let Ok(b) = std::fs::read(&path) {
        return b;
    }
    let Some(media) = media_store().lock().unwrap().get(&(chat, msg)).cloned() else { return Vec::new() };
    let Ok(_permit) = GATE.acquire().await else { return Vec::new() };
    let mut bytes = Vec::new();
    match &media {
        Media::Photo(p) => {
            // the biggest size up to 800 px (type x), else what there is
            let thumbs = p.thumbs();
            let pick = thumbs.iter().filter(|t| size_of_thumb(t).is_some_and(|(w, _)| w <= 1000)).max_by_key(|t| size_of_thumb(t).map_or(0, |(w, _)| w)).or_else(|| thumbs.last());
            if let Some(t) = pick {
                bytes = download(client, t).await;
            }
        }
        Media::Sticker(s) => {
            let mime = s.document.mime_type().unwrap_or("");
            if mime == "image/webp" {
                bytes = download(client, &s.document).await;
            }
            if bytes.is_empty() {
                if let Some(t) = s.document.thumbs().iter().max_by_key(|t| size_of_thumb(t).map_or(0, |(w, _)| w)) {
                    bytes = download(client, t).await;
                }
            }
        }
        Media::Document(d) => {
            let mime = d.mime_type().unwrap_or("");
            if mime == "image/webp" || mime == "image/png" || mime == "image/jpeg" {
                bytes = download(client, d).await;
            } else if let Some(t) = d.thumbs().iter().max_by_key(|t| size_of_thumb(t).map_or(0, |(w, _)| w)) {
                bytes = download(client, t).await;
            }
        }
        _ => {}
    }
    if !bytes.is_empty() {
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let _ = std::fs::write(&path, &bytes);
    }
    bytes
}

async fn download<D: grammers_client::media::Downloadable>(client: &Client, what: &D) -> Vec<u8> {
    if let Some(data) = what.to_data() {
        return data;
    }
    let mut it = client.iter_download(what);
    let mut bytes = Vec::new();
    loop {
        match it.next().await {
            Ok(Some(chunk)) => bytes.extend_from_slice(&chunk),
            Ok(None) => break,
            Err(e) => {
                eprintln!("legramium: download failed: {}", explain(&e));
                return Vec::new();
            }
        }
    }
    bytes
}

/// Start the network thread. Returns the channel the UI sends its commands into.
pub fn spawn(creds: Credentials, out: Outbox<Ev>) -> UnboundedSender<Cmd> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    std::thread::Builder::new()
        .name("legramium-net".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
                Ok(rt) => rt,
                Err(_) => {
                    out.send(Ev::Error { text: "Cannot start the network runtime".into(), login: false });
                    return;
                }
            };
            rt.block_on(run(creds, out, rx));
        })
        .ok();
    tx
}

/// Ask the UI for a step and wait for the answer. None = the UI is gone.
async fn wait_for<T>(rx: &mut UnboundedReceiver<Cmd>, mut pick: impl FnMut(Cmd) -> Option<T>) -> Option<T> {
    loop {
        let c = rx.recv().await?;
        if let Some(v) = pick(c) {
            return Some(v);
        }
    }
}

/// A phone number as Telegram wants it: digits only, whatever spaces, dashes, brackets or `+` the user typed.
fn digits_only(phone: &str) -> String {
    phone.chars().filter(char::is_ascii_digit).collect()
}

fn explain(e: &dyn std::fmt::Display) -> String {
    // the error text of the library carries no secrets (only RPC names and codes)
    e.to_string()
}

async fn run(creds: Credentials, out: Outbox<Ev>, mut rx: UnboundedReceiver<Cmd>) {
    let dir = crate::config::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let session = Arc::new(store::FileSession::open(dir.join("session.json")));
    let SenderPool { runner, handle, updates } = SenderPool::new(Arc::clone(&session), creds.api_id);
    let client = Client::new(handle.clone());
    let pool = tokio::spawn(runner.run());

    match client.is_authorized().await {
        Ok(true) => {}
        Ok(false) => {
            if !login(&client, &creds, &out, &mut rx).await {
                handle.quit();
                return;
            }
        }
        Err(e) => {
            out.send(Ev::Error { text: format!("Cannot reach Telegram: {}", explain(&e)), login: false });
            // stay alive so that the UI is not left without a reader; the user restarts the app
            let _ = wait_for(&mut rx, |_| None::<()>).await;
            return;
        }
    }
    session.flush();

    let me = client.get_me().await.ok().map(|u| u.full_name()).unwrap_or_default();
    out.send(Ev::Ready(me));

    let peers: Peers = Arc::default();
    let objs: PeerObjs = Arc::default();
    match load_dialogs(&client, &peers, &objs).await {
        Ok(list) => {
            eprintln!("legramium: {} chats loaded", list.len());
            out.send(Ev::Chats(list));
            let folders = load_folders(&client).await;
            eprintln!("legramium: {} folders", folders.len());
            out.send(Ev::Folders(folders));
        }
        Err(e) => {
            eprintln!("legramium: loading chats failed: {}", explain(&e));
            out.send(Ev::Error { text: format!("Cannot load chats: {}", explain(&e)), login: false })
        }
    }
    let mut stream = match client.stream_updates(updates, UpdatesConfiguration { catch_up: true }).await {
        Ok(s) => s,
        Err(e) => {
            out.send(Ev::Error { text: format!("Live updates failed: {e}"), login: false });
            return;
        }
    };
    let mut tick = tokio::time::interval(std::time::Duration::from_secs(5));
    loop {
        tokio::select! {
            _ = tick.tick() => session.flush(),
            cmd = rx.recv() => {
                let Some(cmd) = cmd else { break };
                if matches!(cmd, Cmd::SignOut) {
                    let _ = client.sign_out().await;
                    session.wipe();
                    out.send(Ev::Error { text: "Signed out".into(), login: true });
                    break;
                }
                dispatch(&client, &peers, &objs, &out, cmd);
            }
            upd = stream.next() => match upd {
                Ok(Update::NewMessage(m)) => {
                    let chat = chat_id(m.peer_id());
                    if let Ok(Some(r)) = m.peer_ref().await {
                        peers.lock().unwrap().insert(chat, r);
                    }
                    out.send(Ev::Incoming { chat, msg: convert(&m) });
                }
                Ok(_) => {}
                Err(e) => {
                    out.send(Ev::Offline(true));
                    out.send(Ev::Error { text: format!("Connection problem: {}", explain(&e)), login: false });
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    out.send(Ev::Offline(false));
                }
            },
        }
    }
    let _ = stream.sync_update_state().await;
    session.flush();
    handle.quit();
    let _ = pool.await;
}


enum QrEnd {
    /// the UI went away
    Gone,
    /// the user wants the phone number instead
    Back,
    Done,
    Password(PasswordToken),
}

/// base64url without padding, as Telegram wants the token in `tg://login?token=`
fn base64url(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..=c.len() {
            o.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    o
}

/// QR login: show the token, poll until the phone accepts it (the token changes about every 30 s).
async fn qr_login(client: &Client, creds: &Credentials, out: &Outbox<Ev>, rx: &mut UnboundedReceiver<Cmd>) -> QrEnd {
    let mut shown: Vec<u8> = Vec::new();
    loop {
        match client.qr_login_poll(&creds.api_hash).await {
            Ok(QrPoll::Done(_)) => return QrEnd::Done,
            Ok(QrPoll::Token { token, .. }) => {
                if token != shown {
                    out.send(Ev::Qr(format!("tg://login?token={}", base64url(&token))));
                    shown = token;
                }
            }
            Err(SignInError::PasswordRequired(t)) => return QrEnd::Password(t),
            Err(SignInError::SignUpRequired) => {
                out.send(Ev::Error { text: "This number has no Telegram account. Register it in an official app first.".into(), login: true });
                return QrEnd::Back;
            }
            Err(e) => {
                eprintln!("legramium: QR login failed: {}", explain(&e));
                out.send(Ev::Error { text: format!("QR sign-in failed: {}", explain(&e)), login: true });
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(std::time::Duration::from_millis(1500)) => {}
            c = rx.recv() => match c {
                None => return QrEnd::Gone,
                Some(Cmd::UsePhone) => return QrEnd::Back,
                Some(_) => {}
            },
        }
    }
}

/// The login dialogue: phone, code, optional password. Returns false when the UI went away.
async fn login(client: &Client, creds: &Credentials, out: &Outbox<Ev>, rx: &mut UnboundedReceiver<Cmd>) -> bool {
    let fail = |text: String| out.send(Ev::Error { text, login: true });
    // phone -> login token (or a QR scan, which skips the code)
    let mut pw_token = 'auth: {
    let mut token = loop {
        out.send(Ev::NeedPhone);
        let Some(first) = wait_for(rx, |c| match c {
            Cmd::Phone(p) => Some(Some(p)),
            Cmd::Qr => Some(None),
            _ => None,
        })
        .await
        else {
            return false;
        };
        let Some(phone) = first else {
            match qr_login(client, creds, out, rx).await {
                QrEnd::Gone => return false,
                QrEnd::Back => continue,
                QrEnd::Done => return true,
                QrEnd::Password(t) => break 'auth t,
            }
        };
        match client.request_login_code(&digits_only(&phone), &creds.api_hash).await {
            Ok(t) => {
                eprintln!("legramium: code requested, delivered by {:?}, a resend would use {:?}", t.sent, t.next);
                break t;
            }
            Err(e) => {
                eprintln!("legramium: requesting the code failed: {}", explain(&e));
                fail(format!("Could not send the code: {}", explain(&e)))
            }
        }
    };
    // code -> signed in, or a password is needed
    loop {
        out.send(Ev::NeedCode { sent: token.sent.clone(), next: token.next.clone() });
        let Some(cmd) = wait_for(rx, |c| match c {
            Cmd::Code(p) => Some(Some(p)),
            Cmd::Resend => Some(None),
            _ => None,
        })
        .await
        else {
            return false;
        };
        let Some(code) = cmd else {
            match client.resend_login_code(&token).await {
                Ok(t) => {
                    eprintln!("legramium: code resent, delivered by {:?}, next {:?}", t.sent, t.next);
                    token = t
                }
                Err(e) => {
                    eprintln!("legramium: resend failed: {}", explain(&e));
                    fail(format!("Could not resend the code: {}", explain(&e)))
                }
            }
            continue;
        };
        match client.sign_in(&token, code.trim()).await {
            Ok(_) => return true,
            Err(SignInError::PasswordRequired(t)) => break t,
            Err(SignInError::InvalidCode) => fail("That code is not right. Try again.".into()),
            Err(SignInError::SignUpRequired) => {
                fail("This number has no Telegram account. Register it in an official app first.".into());
                return wait_for(rx, |_| None::<()>).await.is_some();
            }
            Err(e) => fail(explain(&e)),
        }
    }
    };
    loop {
        out.send(Ev::NeedPassword(pw_token.hint().unwrap_or("").to_string()));
        let Some(pw) = wait_for(rx, |c| if let Cmd::Password(p) = c { Some(p) } else { None }).await else { return false };
        match client.check_password(pw_token, pw.as_bytes()).await {
            Ok(_) => return true,
            Err(SignInError::InvalidPassword(t)) => {
                fail("Wrong password. Try again.".into());
                pw_token = t;
            }
            Err(e) => {
                fail(explain(&e));
                return false;
            }
        }
    }
}

async fn load_dialogs(client: &Client, peers: &Peers, objs: &PeerObjs) -> Result<Vec<Chat>, grammers_client::InvocationError> {
    use grammers_client::tl;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i32);
    let mut it = client.iter_dialogs();
    let mut list = Vec::new();
    while let Some(d) = it.next().await? {
        let id = chat_id(d.peer_id());
        peers.lock().unwrap().insert(id, d.peer_ref());
        objs.lock().unwrap().insert(id, d.peer().clone());
        let (unread, pinned, muted, read_out) = match &d.raw {
            tl::enums::Dialog::Dialog(x) => {
                let ns: &tl::types::PeerNotifySettings = match &x.notify_settings {
                    tl::enums::PeerNotifySettings::Settings(s) => s,
                };
                (x.unread_count.max(0) as u32, x.pinned, ns.mute_until.is_some_and(|t| t > now), x.read_outbox_max_id)
            }
            _ => (0, false, false, 0),
        };
        let (kind, contact, status) = match d.peer() {
            Peer::User(u) => {
                let status = match u.status() {
                    tl::enums::UserStatus::Online(_) => "online".to_string(),
                    tl::enums::UserStatus::Offline(o) => format!("last seen {}", crate::model::row_time(o.was_online as i64, now as i64)),
                    tl::enums::UserStatus::Recently(_) => "last seen recently".into(),
                    tl::enums::UserStatus::LastWeek(_) => "last seen within a week".into(),
                    tl::enums::UserStatus::LastMonth(_) => "last seen within a month".into(),
                    tl::enums::UserStatus::Empty => String::new(),
                };
                if u.is_bot() { (Kind::Bot, false, "bot".to_string()) } else { (Kind::User, u.contact(), status) }
            }
            Peer::Channel(_) => (Kind::Channel, false, "channel".to_string()),
            _ => (Kind::Group, false, "group".to_string()),
        };
        let last_out = d.last_message.as_ref().is_some_and(|m| m.outgoing());
        let last_id = d.last_message.as_ref().map_or(0, |m| m.id());
        list.push(Chat {
            id,
            title: d.peer().name().unwrap_or("Deleted account").to_string(),
            last: d.last_message.as_ref().map(|m| crate::model::one_line(&describe(m))).unwrap_or_default(),
            date: d.last_message.as_ref().map_or(0, |m| m.date().as_second()),
            unread,
            pinned,
            group: !matches!(d.peer(), Peer::User(_)),
            muted,
            kind,
            contact,
            status,
            last_out,
            last_read: last_out && last_id <= read_out,
            read_out,
        });
    }
    Ok(list)
}

/// The user's chat folders, as the rules Telegram keeps for them.
async fn load_folders(client: &Client) -> Vec<Folder> {
    use grammers_client::tl;
    let Ok(tl::enums::messages::DialogFilters::Filters(f)) = client.invoke(&tl::functions::messages::GetDialogFilters {}).await else { return Vec::new() };
    let peer_id = |p: &tl::enums::InputPeer| -> Option<i64> {
        match p {
            tl::enums::InputPeer::User(u) => Some(u.user_id),
            tl::enums::InputPeer::Chat(c) => Some(-c.chat_id),
            tl::enums::InputPeer::Channel(c) => Some(-1_000_000_000_000 - c.channel_id),
            _ => None,
        }
    };
    f.filters
        .iter()
        .filter_map(|x| match x {
            tl::enums::DialogFilter::Filter(d) => {
                let tl::enums::TextWithEntities::Entities(t) = &d.title;
                Some(Folder {
                    id: d.id,
                    name: t.text.clone(),
                    contacts: d.contacts,
                    non_contacts: d.non_contacts,
                    groups: d.groups,
                    broadcasts: d.broadcasts,
                    bots: d.bots,
                    exclude_muted: d.exclude_muted,
                    exclude_read: d.exclude_read,
                    include: d.include_peers.iter().chain(d.pinned_peers.iter()).filter_map(peer_id).collect(),
                    exclude: d.exclude_peers.iter().filter_map(peer_id).collect(),
                })
            }
            _ => None,
        })
        .collect()
}

/// The profile photo of a peer: from the disk cache (a week), else downloaded (at most four at a time).
async fn avatar_bytes(client: &Client, chat: i64, peer: &Peer) -> Vec<u8> {
    static GATE: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);
    let path = crate::config::data_dir().join("avatars").join(format!("{chat}.img"));
    let fresh = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() < 7 * 86_400);
    if fresh {
        if let Ok(b) = std::fs::read(&path) {
            return b;
        }
    }
    let Ok(_permit) = GATE.acquire().await else { return Vec::new() };
    let photo = match peer.photo(false).await {
        Ok(Some(p)) => p,
        _ => {
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let _ = std::fs::write(&path, b"");
            return Vec::new();
        }
    };
    let mut it = client.iter_download(&photo);
    let mut bytes = Vec::new();
    loop {
        match it.next().await {
            Ok(Some(chunk)) => bytes.extend_from_slice(&chunk),
            Ok(None) => break,
            Err(e) => {
                eprintln!("legramium: avatar of {chat} failed: {}", explain(&e));
                return Vec::new();
            }
        }
    }
    let _ = std::fs::create_dir_all(path.parent().unwrap());
    let _ = std::fs::write(&path, &bytes);
    bytes
}

/// Run one command as its own task so a slow request never blocks the others.
fn dispatch(client: &Client, peers: &Peers, objs: &PeerObjs, out: &Outbox<Ev>, cmd: Cmd) {
    let client = client.clone();
    let out = out.clone();
    let lookup = |chat: i64| peers.lock().ok().and_then(|p| p.get(&chat).copied());
    match cmd {
        Cmd::Avatar(chat) => {
            let peer = objs.lock().ok().and_then(|p| p.get(&chat).cloned());
            tokio::spawn(async move {
                let bytes = match peer {
                    Some(p) => avatar_bytes(&client, chat, &p).await,
                    None => Vec::new(),
                };
                out.send(Ev::Avatar { chat, bytes });
            });
        }
        Cmd::Thumb(chat, msg) => {
            tokio::spawn(async move {
                let bytes = thumb_bytes(&client, chat, msg).await;
                out.send(Ev::Thumb { chat, msg, bytes });
            });
        }
        Cmd::Open(chat) => {
            let Some(peer) = lookup(chat) else { return };
            tokio::spawn(async move { history(&client, &out, chat, peer, None).await });
        }
        Cmd::Older(chat, before) => {
            let Some(peer) = lookup(chat) else { return };
            tokio::spawn(async move { history(&client, &out, chat, peer, Some(before)).await });
        }
        Cmd::Send(chat, text, local) => {
            let Some(peer) = lookup(chat) else {
                out.send(Ev::SendFailed { chat, local });
                return;
            };
            tokio::spawn(async move {
                match client.send_message(peer, text.as_str()).await {
                    Ok(m) => out.send(Ev::Sent { chat, msg: convert(&m), local }),
                    Err(e) => {
                        out.send(Ev::SendFailed { chat, local });
                        out.send(Ev::Error { text: format!("Not sent: {e}"), login: false });
                    }
                }
            });
        }
        Cmd::MarkRead(chat) => {
            let Some(peer) = lookup(chat) else { return };
            tokio::spawn(async move {
                let _ = client.mark_as_read(peer).await;
            });
        }
        // handled by the caller
        Cmd::Phone(_) | Cmd::Code(_) | Cmd::Resend | Cmd::Password(_) | Cmd::Qr | Cmd::UsePhone | Cmd::SignOut | Cmd::Avatar(_) | Cmd::Thumb(..) => {}
    }
}

async fn history(client: &Client, out: &Outbox<Ev>, chat: i64, peer: PeerRef, before: Option<i32>) {
    let mut it = client.iter_messages(peer).limit(50);
    if let Some(b) = before {
        it = it.offset_id(b);
    }
    let mut msgs = Vec::new();
    loop {
        match it.next().await {
            Ok(Some(m)) => msgs.push(convert(&m)),
            Ok(None) => break,
            Err(e) => {
                out.send(Ev::Error { text: format!("Cannot load messages: {e}"), login: false });
                break;
            }
        }
    }
    out.send(Ev::History { chat, msgs, older: before.is_some() });
}

#[cfg(test)]
mod phone_tests {
    use super::digits_only;
    #[test]
    fn phone_is_reduced_to_digits() {
        assert_eq!(digits_only("+380 93 143 38 49"), "380931433849");
        assert_eq!(digits_only(" +38 (093) 143-38-49 "), "380931433849");
    }
}
