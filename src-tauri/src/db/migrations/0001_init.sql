-- Momentum local schema v1.
-- Conventions: ids are UUID text; timestamps are UTC RFC 3339 text; *_date / *_on columns are local
-- calendar dates (YYYY-MM-DD). Synced tables carry version (last server version seen, NULL = never
-- synced) and deleted_at (tombstone). Columns not listed in sync::entities are local-only caches.

-- ---------- local-only ----------
CREATE TABLE preferences (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL            -- JSON value
);

CREATE TABLE meta (              -- device id, sync cursor, linked account
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

-- Reference curriculum: seeded identically on every device, versioned by migrations, not synced.
CREATE TABLE phases (
  id      TEXT PRIMARY KEY,
  slug    TEXT NOT NULL UNIQUE,
  ord     INTEGER NOT NULL,
  title   TEXT NOT NULL,
  summary TEXT NOT NULL
);

CREATE TABLE milestones (
  id           TEXT PRIMARY KEY,
  phase_id     TEXT NOT NULL REFERENCES phases(id),
  slug         TEXT NOT NULL UNIQUE,
  ord          INTEGER NOT NULL,
  title        TEXT NOT NULL,
  summary      TEXT NOT NULL,
  target_level INTEGER NOT NULL CHECK (target_level BETWEEN 1 AND 5)
);

CREATE TABLE milestone_deps (
  milestone_id  TEXT NOT NULL REFERENCES milestones(id),
  depends_on_id TEXT NOT NULL REFERENCES milestones(id),
  PRIMARY KEY (milestone_id, depends_on_id)
);

-- ---------- synced ----------
CREATE TABLE learning_items (
  id                   TEXT PRIMARY KEY,
  kind                 TEXT NOT NULL CHECK (kind IN ('java','lld','spring','backend','capstone','interview')),
  milestone_id         TEXT REFERENCES milestones(id),
  slug                 TEXT UNIQUE,              -- seed items only
  title                TEXT NOT NULL,
  summary              TEXT NOT NULL DEFAULT '',
  practical_task       TEXT NOT NULL DEFAULT '',
  ord                  INTEGER NOT NULL DEFAULT 0,
  stage                INTEGER NOT NULL DEFAULT 0 CHECK (stage BETWEEN 0 AND 5),
  understanding        INTEGER CHECK (understanding BETWEEN 1 AND 5),
  confidence           INTEGER CHECK (confidence BETWEEN 1 AND 5),
  checklist            TEXT NOT NULL DEFAULT '{}', -- JSON object step -> bool
  evidence             TEXT NOT NULL DEFAULT '',
  notes                TEXT NOT NULL DEFAULT '',
  mistakes             TEXT NOT NULL DEFAULT '',
  example              TEXT NOT NULL DEFAULT '',
  links                TEXT NOT NULL DEFAULT '[]', -- JSON array of {label,url,kind}
  related_item_id      TEXT,
  next_review_on       TEXT,
  review_interval_days INTEGER,
  last_reviewed_on     TEXT,
  created_at           TEXT NOT NULL,
  updated_at           TEXT NOT NULL,
  version              INTEGER,
  deleted_at           TEXT
);
CREATE INDEX idx_learning_kind ON learning_items(kind, ord) WHERE deleted_at IS NULL;
CREATE INDEX idx_learning_milestone ON learning_items(milestone_id) WHERE deleted_at IS NULL;
CREATE INDEX idx_learning_review ON learning_items(next_review_on)
  WHERE deleted_at IS NULL AND next_review_on IS NOT NULL;

CREATE TABLE dsa_problems (
  id                   TEXT PRIMARY KEY,
  title                TEXT NOT NULL,
  url                  TEXT NOT NULL DEFAULT '',
  platform             TEXT NOT NULL DEFAULT '',
  pattern              TEXT NOT NULL,
  difficulty           TEXT NOT NULL CHECK (difficulty IN ('easy','medium','hard')),
  key_insight          TEXT NOT NULL DEFAULT '',
  notes                TEXT NOT NULL DEFAULT '',
  -- derived from dsa_attempts (local cache, recomputed after every local or pulled attempt)
  mastery              INTEGER NOT NULL DEFAULT 0 CHECK (mastery BETWEEN 0 AND 5),
  confidence           INTEGER,
  next_review_on       TEXT,
  review_interval_days INTEGER,
  last_attempted_on    TEXT,
  created_at           TEXT NOT NULL,
  updated_at           TEXT NOT NULL,
  version              INTEGER,
  deleted_at           TEXT
);
CREATE INDEX idx_dsa_pattern ON dsa_problems(pattern) WHERE deleted_at IS NULL;
CREATE INDEX idx_dsa_review ON dsa_problems(next_review_on)
  WHERE deleted_at IS NULL AND next_review_on IS NOT NULL;

CREATE TABLE dsa_attempts (
  id              TEXT PRIMARY KEY,
  problem_id      TEXT NOT NULL,                -- no FK: sync can deliver rows out of order
  attempted_on    TEXT NOT NULL,
  minutes         INTEGER NOT NULL DEFAULT 0 CHECK (minutes BETWEEN 0 AND 600),
  solved          INTEGER NOT NULL CHECK (solved IN (0,1)),
  hints_used      INTEGER NOT NULL DEFAULT 0 CHECK (hints_used BETWEEN 0 AND 20),
  solution_viewed INTEGER NOT NULL CHECK (solution_viewed IN (0,1)),
  explained       INTEGER NOT NULL DEFAULT 0 CHECK (explained IN (0,1)),
  confidence      INTEGER NOT NULL CHECK (confidence BETWEEN 1 AND 5),
  mistakes        TEXT NOT NULL DEFAULT '',
  insight         TEXT NOT NULL DEFAULT '',
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL,
  version         INTEGER,
  deleted_at      TEXT
);
CREATE INDEX idx_attempts_problem ON dsa_attempts(problem_id, attempted_on);

CREATE TABLE schedule_blocks (
  id         TEXT PRIMARY KEY,
  slot       TEXT NOT NULL CHECK (slot IN ('workday','night')),
  category   TEXT NOT NULL,
  title      TEXT NOT NULL,
  minutes    INTEGER NOT NULL CHECK (minutes BETWEEN 5 AND 240),
  ord        INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version    INTEGER,
  deleted_at TEXT
);

CREATE TABLE daily_plans (
  id               TEXT PRIMARY KEY,         -- uuid v5 of the date, identical on every device
  plan_date        TEXT NOT NULL UNIQUE,
  mode             TEXT NOT NULL CHECK (mode IN ('full','reduced','minimum')),
  capacity_minutes INTEGER NOT NULL CHECK (capacity_minutes BETWEEN 0 AND 720),
  generated        INTEGER NOT NULL DEFAULT 0,   -- local: tasks generated on this device
  note             TEXT NOT NULL DEFAULT '',
  created_at       TEXT NOT NULL,
  updated_at       TEXT NOT NULL,
  version          INTEGER,
  deleted_at       TEXT
);

CREATE TABLE tasks (
  id                TEXT PRIMARY KEY,
  title             TEXT NOT NULL,
  description       TEXT NOT NULL DEFAULT '',
  category          TEXT NOT NULL CHECK (category IN
                      ('java','dsa','lld','spring','backend','capstone','interview','review','other')),
  estimated_minutes INTEGER NOT NULL CHECK (estimated_minutes BETWEEN 5 AND 600),
  priority          INTEGER NOT NULL DEFAULT 2 CHECK (priority BETWEEN 1 AND 3),
  milestone_id      TEXT,
  learning_item_id  TEXT,
  dsa_problem_id    TEXT,
  plan_date         TEXT,                       -- NULL = backlog
  slot              TEXT NOT NULL DEFAULT 'any' CHECK (slot IN ('workday','night','any')),
  ord               INTEGER NOT NULL DEFAULT 0,
  status            TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo','done','skipped')),
  source            TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual','generated')),
  evidence          TEXT NOT NULL DEFAULT '',
  manual_minutes    INTEGER NOT NULL DEFAULT 0 CHECK (manual_minutes BETWEEN 0 AND 600),
  completed_at      TEXT,
  created_at        TEXT NOT NULL,
  updated_at        TEXT NOT NULL,
  version           INTEGER,
  deleted_at        TEXT
);
CREATE INDEX idx_tasks_date ON tasks(plan_date, status) WHERE deleted_at IS NULL;

CREATE TABLE study_sessions (
  id                  TEXT PRIMARY KEY,
  task_id             TEXT,                     -- no FK: sync can deliver rows out of order
  device_id           TEXT NOT NULL,
  session_date        TEXT NOT NULL,
  state               TEXT NOT NULL CHECK (state IN ('running','paused','completed','stopped','abandoned')),
  planned_minutes     INTEGER NOT NULL,
  accumulated_seconds INTEGER NOT NULL DEFAULT 0,
  resumed_at          TEXT,                     -- set while running
  started_at          TEXT NOT NULL,
  ended_at            TEXT,
  created_at          TEXT NOT NULL,
  updated_at          TEXT NOT NULL,
  version             INTEGER,
  deleted_at          TEXT
);
CREATE INDEX idx_sessions_date ON study_sessions(session_date);
CREATE INDEX idx_sessions_task ON study_sessions(task_id);

CREATE TABLE progress_events (                  -- append-only history of evidence changes
  id          TEXT PRIMARY KEY,
  occurred_on TEXT NOT NULL,
  entity      TEXT NOT NULL,
  entity_id   TEXT NOT NULL,
  area        TEXT NOT NULL,
  from_level  INTEGER NOT NULL,
  to_level    INTEGER NOT NULL,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL,
  version     INTEGER,
  deleted_at  TEXT
);
CREATE INDEX idx_progress_on ON progress_events(occurred_on);

CREATE TABLE achievements (
  id         TEXT PRIMARY KEY,                  -- uuid v5 of kind+ref: earned once everywhere
  kind       TEXT NOT NULL,
  title      TEXT NOT NULL,
  detail     TEXT NOT NULL DEFAULT '',
  earned_on  TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version    INTEGER,
  deleted_at TEXT
);
CREATE INDEX idx_achievements_on ON achievements(earned_on);

CREATE TABLE weekly_reviews (
  id         TEXT PRIMARY KEY,                  -- uuid v5 of week_start
  week_start TEXT NOT NULL UNIQUE,
  went_well  TEXT NOT NULL DEFAULT '',
  was_hard   TEXT NOT NULL DEFAULT '',
  next_focus TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  version    INTEGER,
  deleted_at TEXT
);

-- ---------- sync infrastructure (local-only) ----------
CREATE TABLE outbox (
  op_id        TEXT PRIMARY KEY,                -- also the server idempotency key
  user_id      TEXT,                            -- NULL until an account is linked
  entity       TEXT NOT NULL,
  entity_id    TEXT NOT NULL,
  op           TEXT NOT NULL CHECK (op IN ('upsert','delete')),
  payload      TEXT NOT NULL,                   -- JSON of changed synced fields
  base         TEXT NOT NULL DEFAULT '{}',      -- JSON of those fields before the edit (3-way merge)
  base_version INTEGER,
  status       TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','inflight','failed','done')),
  attempts     INTEGER NOT NULL DEFAULT 0,
  last_error   TEXT,
  created_at   TEXT NOT NULL,
  updated_at   TEXT NOT NULL
);
CREATE INDEX idx_outbox_status ON outbox(status, created_at);
CREATE INDEX idx_outbox_entity ON outbox(entity, entity_id, status);

CREATE TABLE sync_conflicts (
  id           TEXT PRIMARY KEY,
  entity       TEXT NOT NULL,
  entity_id    TEXT NOT NULL,
  field        TEXT NOT NULL,                   -- '*' for a whole-row delete/edit conflict
  local_value  TEXT NOT NULL,                   -- JSON
  server_value TEXT NOT NULL,                   -- JSON
  detected_at  TEXT NOT NULL,
  resolved_at  TEXT,
  resolution   TEXT
);

CREATE TABLE reminder_log (
  fired_on TEXT NOT NULL,
  key      TEXT NOT NULL,
  fired_at TEXT NOT NULL,
  PRIMARY KEY (fired_on, key)
);
