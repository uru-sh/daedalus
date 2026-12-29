create table if not exists notes (id serial primary key, note text not null);
select count(note) from notes;
