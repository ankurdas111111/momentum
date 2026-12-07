-- Momentum cloud sync (Supabase Postgres).
--
-- Design (docs/sync.md): SQLite on each device is the source of truth for daily use; this schema
-- stores one versioned JSON document per synced record so devices can back up and converge.
--   * sync_records: one row per (user, record). Primary key includes user_id, so deterministic
--     record ids (seed curriculum, per-day plans) never collide between accounts.
--   * version / server_seq are set by the server only (trigger); client clocks never order data.
--   * Deletes are soft (deleted_at) so they reach every device.
--   * apply_ops() is the only write path the app uses. It is SECURITY INVOKER: RLS still applies.
--   * Clients use the publishable (anon) key + the user's JWT. No service_role key in the app.

create sequence if not exists public.sync_seq;

create table if not exists public.sync_records (
  user_id    uuid        not null default auth.uid() references auth.users (id) on delete cascade,
  id         uuid        not null,
  entity     text        not null check (entity in (
               'learning_items', 'dsa_problems', 'dsa_attempts', 'schedule_blocks', 'daily_plans',
               'tasks', 'study_sessions', 'progress_events', 'achievements', 'weekly_reviews')),
  data       jsonb       not null default '{}'::jsonb
               check (jsonb_typeof(data) = 'object' and pg_column_size(data) < 65536),
  version    bigint      not null default 1,
  server_seq bigint      not null default 0,
  updated_at timestamptz not null default now(),
  deleted_at timestamptz,
  primary key (user_id, id)
);

-- Incremental pull: WHERE user_id = auth.uid() AND server_seq > $cursor ORDER BY server_seq.
create index if not exists sync_records_user_seq_idx on public.sync_records (user_id, server_seq);

create table if not exists public.applied_ops (
  user_id    uuid        not null default auth.uid() references auth.users (id) on delete cascade,
  op_id      uuid        not null,
  applied_at timestamptz not null default now(),
  primary key (user_id, op_id)
);

create table if not exists public.devices (
  user_id      uuid        not null default auth.uid() references auth.users (id) on delete cascade,
  device_id    uuid        not null,
  platform     text        not null default '' check (length(platform) <= 32),
  app_version  text        not null default '' check (length(app_version) <= 32),
  last_seen_at timestamptz not null default now(),
  primary key (user_id, device_id)
);

-- ---------- server-owned versioning ----------
create or replace function public.sync_records_bump()
returns trigger
language plpgsql
set search_path = ''
as $$
begin
  new.server_seq := nextval('public.sync_seq');
  new.updated_at := now();
  if tg_op = 'UPDATE' then
    new.version := old.version + 1;
    new.user_id := old.user_id;   -- ownership never changes
    new.entity := old.entity;
  else
    new.version := 1;
  end if;
  return new;
end;
$$;

drop trigger if exists sync_records_bump on public.sync_records;
create trigger sync_records_bump
  before insert or update on public.sync_records
  for each row execute function public.sync_records_bump();

-- ---------- row level security ----------
alter table public.sync_records enable row level security;
alter table public.applied_ops enable row level security;
alter table public.devices enable row level security;

drop policy if exists "own records: read" on public.sync_records;
drop policy if exists "own records: insert" on public.sync_records;
drop policy if exists "own records: update" on public.sync_records;
create policy "own records: read" on public.sync_records
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "own records: insert" on public.sync_records
  for insert to authenticated with check ((select auth.uid()) = user_id);
create policy "own records: update" on public.sync_records
  for update to authenticated using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);
-- No delete policy: records are tombstoned, never hard-deleted by clients.

drop policy if exists "own ops: read" on public.applied_ops;
drop policy if exists "own ops: insert" on public.applied_ops;
create policy "own ops: read" on public.applied_ops
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "own ops: insert" on public.applied_ops
  for insert to authenticated with check ((select auth.uid()) = user_id);

drop policy if exists "own devices: read" on public.devices;
drop policy if exists "own devices: insert" on public.devices;
drop policy if exists "own devices: update" on public.devices;
create policy "own devices: read" on public.devices
  for select to authenticated using ((select auth.uid()) = user_id);
create policy "own devices: insert" on public.devices
  for insert to authenticated with check ((select auth.uid()) = user_id);
create policy "own devices: update" on public.devices
  for update to authenticated using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);

revoke all on public.sync_records, public.applied_ops, public.devices from anon;
grant select, insert, update on public.sync_records, public.applied_ops, public.devices to authenticated;
grant usage, select on sequence public.sync_seq to authenticated;

-- ---------- RPC: apply a batch of client operations ----------
-- Per op: idempotent by op_id; optimistic concurrency by base_version; one result per op, so one
-- bad op never fails the batch (each op runs in its own subtransaction).
create or replace function public.apply_ops(ops jsonb)
returns jsonb
language plpgsql
security invoker
set search_path = ''
as $$
declare
  uid      uuid := auth.uid();
  op       jsonb;
  results  jsonb := '[]'::jsonb;
  cur      public.sync_records;
  v_op_id  uuid;
  v_id     uuid;
  v_entity text;
  v_kind   text;
  v_patch  jsonb;
  v_base   bigint;
begin
  if uid is null then
    raise exception 'not authenticated' using errcode = '28000';
  end if;
  if jsonb_typeof(ops) <> 'array' or jsonb_array_length(ops) > 200 then
    raise exception 'ops must be an array of at most 200 operations' using errcode = '22023';
  end if;

  for op in select value from jsonb_array_elements(ops) loop
    v_op_id := null;
    begin
      v_op_id  := (op ->> 'op_id')::uuid;
      v_id     := (op ->> 'id')::uuid;
      v_entity := op ->> 'entity';
      v_kind   := op ->> 'op';
      v_patch  := coalesce(op -> 'patch', '{}'::jsonb);
      v_base   := (op ->> 'base_version')::bigint;

      if v_kind not in ('upsert', 'delete') or jsonb_typeof(v_patch) <> 'object' then
        results := results || jsonb_build_object('op_id', v_op_id, 'status', 'rejected', 'reason', 'invalid operation');
        continue;
      end if;

      select * into cur from public.sync_records r where r.user_id = uid and r.id = v_id for update;

      if exists (select 1 from public.applied_ops a where a.user_id = uid and a.op_id = v_op_id) then
        results := results || jsonb_build_object(
          'op_id', v_op_id, 'status', 'duplicate', 'version', cur.version,
          'row', case when cur.id is null then null else public.sync_row_json(cur) end);
        continue;
      end if;

      if cur.id is not null then
        if cur.entity <> v_entity then
          results := results || jsonb_build_object('op_id', v_op_id, 'status', 'rejected', 'reason', 'entity mismatch');
          continue;
        end if;
        if v_base is distinct from cur.version then
          results := results || jsonb_build_object(
            'op_id', v_op_id, 'status', 'conflict', 'version', cur.version, 'row', public.sync_row_json(cur));
          continue;
        end if;
        update public.sync_records r
           set data = r.data || v_patch,
               deleted_at = case when v_kind = 'delete' then now() else null end
         where r.user_id = uid and r.id = v_id
        returning * into cur;
      else
        insert into public.sync_records (user_id, id, entity, data, deleted_at)
        values (uid, v_id, v_entity, v_patch, case when v_kind = 'delete' then now() end)
        returning * into cur;
      end if;

      insert into public.applied_ops (user_id, op_id) values (uid, v_op_id);
      results := results || jsonb_build_object(
        'op_id', v_op_id, 'status', 'applied', 'version', cur.version, 'row', public.sync_row_json(cur));
    exception when others then
      results := results || jsonb_build_object('op_id', v_op_id, 'status', 'rejected', 'reason', sqlerrm);
    end;
  end loop;
  return results;
end;
$$;

create or replace function public.sync_row_json(r public.sync_records)
returns jsonb
language sql
immutable
set search_path = ''
as $$
  select jsonb_build_object(
    'id', r.id, 'entity', r.entity, 'data', r.data, 'version', r.version,
    'server_seq', r.server_seq, 'deleted_at', r.deleted_at);
$$;

create or replace function public.touch_device(p_device_id uuid, p_platform text, p_app_version text)
returns void
language sql
security invoker
set search_path = ''
as $$
  insert into public.devices (user_id, device_id, platform, app_version, last_seen_at)
  values (auth.uid(), p_device_id, left(p_platform, 32), left(p_app_version, 32), now())
  on conflict (user_id, device_id)
  do update set platform = excluded.platform, app_version = excluded.app_version, last_seen_at = now();
$$;

revoke execute on function public.apply_ops(jsonb) from public, anon;
revoke execute on function public.touch_device(uuid, text, text) from public, anon;
revoke execute on function public.sync_records_bump() from public, anon, authenticated;
grant execute on function public.apply_ops(jsonb) to authenticated;
grant execute on function public.touch_device(uuid, text, text) to authenticated;
grant execute on function public.sync_row_json(public.sync_records) to authenticated;
