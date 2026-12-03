-- Request-body overrides applied to every upstream request for this
-- channel-model binding: {"thinking": {"type": "adaptive"}} replaces the
-- client's value for that key. JSON text, like providers.endpoints.
ALTER TABLE channel_models ADD COLUMN IF NOT EXISTS extra_params TEXT;
