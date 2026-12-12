# Memrium Legramium

A Telegram client on the in-house Chebrium toolkit (Wayland, software-drawn, redraws only on input, animation or
network traffic). The protocol is [`grammers`](https://codeberg.org/Lonami/grammers) running on a tokio runtime in its
own thread (`net.rs`); the UI never blocks on it.

Status: MVP. Phone login (code, then the 2FA password if the account has one), chat list with unread badges and
previews, message history with bubbles (older pages load when you scroll up), sending text, live incoming messages.
Avatars are coloured circles with initials. Not done: media, stickers, profile photos, editing/deleting, search inside
chats. Not possible with `grammers`: secret chats and calls.

## Setup: API id and hash

Telegram requires every app to carry its own credentials.

1. Open <https://my.telegram.org> and sign in with your phone number.
2. Choose "API development tools" and create an application (any name).
3. Put the two values into `$XDG_CONFIG_HOME/memrium/legramium.toml` (usually `~/.config/memrium/legramium.toml`):

   ```toml
   api_id = 12345
   api_hash = "0123456789abcdef0123456789abcdef"
   ```

   or export `LEGRAMIUM_API_ID` and `LEGRAMIUM_API_HASH` (the environment wins over the file).

Without them the app starts on a setup screen that explains this and has a "Check again" button.
Keep `api_hash` private; the app never logs or prints it, codes or passwords.

## Files

- Session: `$XDG_DATA_HOME/memrium/legramium/session.json` (mode 0600; it holds the account's auth key).
  Delete it to sign out locally.
- `main.rs` state and event loop, `net.rs` Telegram + session storage, `model.rs` data and stores, `layout.rs` text
  wrapping and bubble layout, `view.rs` messenger screen, `login.rs` sign-in screens, `config.rs` credentials.

## Build and test

```
nix-shell --run 'cargo build --release --bin memrium_legramium'
nix-shell --run 'LEGRAMIUM_SHOT=/some/dir cargo test --release --bin memrium_legramium'
```

The tests use a fake data source (no network) and write screenshots of the chat list and conversations to
`$LEGRAMIUM_SHOT` when it is set.
