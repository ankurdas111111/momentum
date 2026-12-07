-- Behaviour tests for the sync migration. Every check raises on failure; the run must end with
-- "ALL SYNC SQL TESTS PASSED". Run via supabase/tests/run_local.sh (throwaway Postgres cluster).
\set ON_ERROR_STOP on

create or replace function pg_temp.as_user(u text) returns void language plpgsql as $$
begin
  perform set_config('request.jwt.claim.sub', u, false);
  execute 'set role authenticated';
end $$;

create or replace function pg_temp.check(ok boolean, what text) returns void language plpgsql as $$
begin
  if not coalesce(ok, false) then raise exception 'FAILED: %', what; end if;
  raise notice 'ok: %', what;
end $$;

-- ---------- user A: insert, duplicate, conflict, update, delete ----------
select pg_temp.as_user('00000000-0000-0000-0000-00000000000a');

select pg_temp.check(
  (public.apply_ops('[{"op_id":"10000000-0000-0000-0000-000000000001","entity":"dsa_problems","id":"20000000-0000-0000-0000-000000000001","op":"upsert","patch":{"title":"Two Sum","pattern":"Hashing","difficulty":"easy"},"base_version":null}]'::jsonb)
   -> 0 ->> 'status') = 'applied', 'insert applies');

select pg_temp.check(
  (public.apply_ops('[{"op_id":"10000000-0000-0000-0000-000000000001","entity":"dsa_problems","id":"20000000-0000-0000-0000-000000000001","op":"upsert","patch":{"title":"replayed"},"base_version":null}]'::jsonb)
   -> 0 ->> 'status') = 'duplicate', 'replaying the same op_id is a no-op');

select pg_temp.check((select data ->> 'title' from public.sync_records where id = '20000000-0000-0000-0000-000000000001') = 'Two Sum',
  'duplicate did not change data');

select pg_temp.check(
  (public.apply_ops('[{"op_id":"10000000-0000-0000-0000-000000000002","entity":"dsa_problems","id":"20000000-0000-0000-0000-000000000001","op":"upsert","patch":{"notes":"stale"},"base_version":null}]'::jsonb)
   -> 0 ->> 'status') = 'conflict', 'stale base_version is a conflict');

select pg_temp.check(
  (public.apply_ops('[{"op_id":"10000000-0000-0000-0000-000000000003","entity":"dsa_problems","id":"20000000-0000-0000-0000-000000000001","op":"upsert","patch":{"notes":"use complements"},"base_version":1}]'::jsonb)
   -> 0 ->> 'version')::int = 2, 'matching base_version applies and bumps version');

select pg_temp.check((select data ->> 'title' = 'Two Sum' and data ->> 'notes' = 'use complements'
                      from public.sync_records where id = '20000000-0000-0000-0000-000000000001'),
  'patch merges into existing data');

select pg_temp.check(
  (public.apply_ops('[{"op_id":"10000000-0000-0000-0000-000000000004","entity":"tasks","id":"20000000-0000-0000-0000-000000000001","op":"upsert","patch":{},"base_version":2}]'::jsonb)
   -> 0 ->> 'status') = 'rejected', 'changing a record''s entity is rejected');

select pg_temp.check(
  (public.apply_ops('[{"op_id":"10000000-0000-0000-0000-000000000005","entity":"dsa_problems","id":"20000000-0000-0000-0000-000000000001","op":"delete","patch":{},"base_version":2}]'::jsonb)
   -> 0 -> 'row' ->> 'deleted_at') is not null, 'delete is a tombstone');

select pg_temp.check(
  (select count(*) from jsonb_array_elements(public.apply_ops('[
     {"op_id":"10000000-0000-0000-0000-000000000006","entity":"nope","id":"20000000-0000-0000-0000-000000000009","op":"upsert","patch":{},"base_version":null},
     {"op_id":"10000000-0000-0000-0000-000000000007","entity":"tasks","id":"20000000-0000-0000-0000-000000000002","op":"upsert","patch":{"title":"ok"},"base_version":null}
   ]'::jsonb)) e where e ->> 'status' in ('rejected','applied')) = 2, 'one bad op does not fail the batch');

select pg_temp.check((select count(*) from public.sync_records) = 2, 'bad entity row was not written');

select pg_temp.check(
  (select bool_and(s2 > s1) from (select server_seq s1, lead(server_seq) over (order by server_seq) s2 from public.sync_records) x where s2 is not null),
  'server_seq is strictly increasing');

select public.touch_device('30000000-0000-0000-0000-000000000001', 'macos', '0.1.0');
select public.touch_device('30000000-0000-0000-0000-000000000001', 'macos', '0.1.1');
select pg_temp.check((select app_version from public.devices) = '0.1.1', 'touch_device upserts');

-- ---------- user B: isolation ----------
reset role;
select pg_temp.as_user('00000000-0000-0000-0000-00000000000b');

select pg_temp.check((select count(*) from public.sync_records) = 0, 'B cannot see A''s records');
select pg_temp.check((select count(*) from public.devices) = 0, 'B cannot see A''s devices');

select pg_temp.check(
  (public.apply_ops('[{"op_id":"10000000-0000-0000-0000-000000000001","entity":"dsa_problems","id":"20000000-0000-0000-0000-000000000001","op":"upsert","patch":{"title":"B''s own"},"base_version":null}]'::jsonb)
   -> 0 ->> 'status') = 'applied', 'same record id and op id are independent per user');

do $$ begin
  insert into public.sync_records (user_id, id, entity) values ('00000000-0000-0000-0000-00000000000a', gen_random_uuid(), 'tasks');
  raise exception 'FAILED: B wrote a row owned by A';
exception when insufficient_privilege then raise notice 'ok: RLS blocks writing rows for another user';
end $$;

update public.sync_records set data = '{}'::jsonb where user_id = '00000000-0000-0000-0000-00000000000a';
reset role;
select pg_temp.check((select data ->> 'title' from public.sync_records
                      where user_id = '00000000-0000-0000-0000-00000000000a' and id = '20000000-0000-0000-0000-000000000001') = 'Two Sum',
  'B''s update of A''s rows changed nothing');

-- ---------- anon ----------
set role anon;
do $$ begin
  perform count(*) from public.sync_records;
  raise exception 'FAILED: anon can read sync_records';
exception when insufficient_privilege then raise notice 'ok: anon has no access';
end $$;
do $$ begin
  perform public.apply_ops('[]'::jsonb);
  raise exception 'FAILED: anon can call apply_ops';
exception when insufficient_privilege then raise notice 'ok: anon cannot call apply_ops';
end $$;
reset role;

select 'ALL SYNC SQL TESTS PASSED' as result;
