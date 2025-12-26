-- Example table for demonstration purposes
-- Replace this with your own domain models
CREATE TABLE IF NOT EXISTS items (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    price NUMERIC NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Create an index on the name field for better query performance
CREATE INDEX IF NOT EXISTS idx_items_name ON items(name);

-- Create an index on the is_active field for filtering
CREATE INDEX IF NOT EXISTS idx_items_is_active ON items(is_active);
