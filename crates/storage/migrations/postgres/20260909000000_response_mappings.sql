-- Maps OpenAI Responses API response ids to the channel that created them,
-- so GET/cancel/delete auxiliary requests route back to the same upstream.
CREATE TABLE IF NOT EXISTS response_mappings (
    response_id TEXT PRIMARY KEY,
    channel_id  TEXT NOT NULL,
    model_name  TEXT,
    key_id      TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_response_mappings_created_at
    ON response_mappings (created_at);
