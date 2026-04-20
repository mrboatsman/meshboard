-- API tokens for external bots and integrations. The plaintext token is
-- shown once at creation; only its SHA-256 hash is persisted. The `channels`
-- column is a CSV of allowed mesh channel indices for the `send` scope —
-- NULL means "all channels".
CREATE TABLE IF NOT EXISTS api_tokens (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    label        TEXT    NOT NULL,
    token_hash   TEXT    NOT NULL UNIQUE,
    token_prefix TEXT    NOT NULL,
    scopes       TEXT    NOT NULL DEFAULT 'send',
    channels     TEXT,
    created_at   TEXT    NOT NULL,
    last_used_at TEXT,
    revoked_at   TEXT
);

CREATE INDEX IF NOT EXISTS idx_api_tokens_active_hash
    ON api_tokens(token_hash)
    WHERE revoked_at IS NULL;
