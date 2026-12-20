-- The module's own settings, such as the key its Torznab feed checks.
CREATE TABLE IF NOT EXISTS module_settings (
    key    TEXT PRIMARY KEY,
    value  TEXT NOT NULL
);
