-- The usage table has an index per filter column (key_id, model_name,
-- user_id); channel_id had none.
CREATE INDEX IF NOT EXISTS idx_usage_channel_date ON usage_records (channel_id, created_at);
