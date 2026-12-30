-- Opt-in, anonymous telemetry. No IP addresses, paths, repo names or source are stored.
CREATE TABLE IF NOT EXISTS telemetry_events (
    id            BIGSERIAL PRIMARY KEY,
    received_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    day           DATE        NOT NULL DEFAULT CURRENT_DATE,
    client        TEXT        NOT NULL,          -- cli | action | vscode | web | api
    tool_version  TEXT        NOT NULL,
    os            TEXT,
    ci            BOOLEAN     NOT NULL DEFAULT FALSE,
    duration_ms   BIGINT      NOT NULL,
    rule_ids      TEXT[]      NOT NULL DEFAULT '{}',
    -- sha256(daily_salt || client_ip): lets us count distinct callers per day
    -- without being able to recover or link the IP across days.
    caller_day_hash TEXT      NOT NULL
);
CREATE INDEX IF NOT EXISTS telemetry_events_day_idx ON telemetry_events (day);

-- Hosted analyze calls, aggregated (no source, no findings content).
CREATE TABLE IF NOT EXISTS analyze_calls (
    id            BIGSERIAL PRIMARY KEY,
    received_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    day           DATE        NOT NULL DEFAULT CURRENT_DATE,
    keyed         BOOLEAN     NOT NULL,
    outcome       TEXT        NOT NULL,          -- ok | parse_error | rejected | timeout | error
    duration_ms   BIGINT      NOT NULL,
    findings      INTEGER     NOT NULL DEFAULT 0,
    caller_day_hash TEXT      NOT NULL
);
CREATE INDEX IF NOT EXISTS analyze_calls_day_idx ON analyze_calls (day);
