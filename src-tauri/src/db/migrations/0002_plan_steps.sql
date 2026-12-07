-- The user's own ordered study plan, imported from CSV. Local to this device (not in sync_records yet).
CREATE TABLE plan_steps (
  id          TEXT PRIMARY KEY,
  track       TEXT NOT NULL CHECK (track IN ('java','dsa','lld','spring','backend','capstone','interview','other')),
  ord         INTEGER NOT NULL,
  title       TEXT NOT NULL,
  minutes     INTEGER,
  notes       TEXT NOT NULL DEFAULT '',
  status      TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo','doing','done')),
  done_on     TEXT,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL
);
CREATE INDEX idx_plan_steps_track ON plan_steps(track, ord);

-- Which plan step a task works on (local column; tasks still sync their title and description).
ALTER TABLE tasks ADD COLUMN plan_step_id TEXT;
