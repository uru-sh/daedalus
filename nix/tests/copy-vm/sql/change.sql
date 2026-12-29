-- The change a newer version makes once, for which it takes its time.
select exists (select from information_schema.columns
  where table_name = 'notes' and column_name = 'note') as old \gset
\if :old
  alter table notes rename column note to body;
  update notes set body = upper(body);
  select pg_sleep(15);
\endif
