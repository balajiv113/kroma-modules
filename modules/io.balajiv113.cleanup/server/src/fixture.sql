CREATE TABLE users(id TEXT PRIMARY KEY, username TEXT);
INSERT INTO users VALUES ('a','Ana'),('b','Bob');
CREATE TABLE watched(user_id,item_id,watched_at);
INSERT INTO watched VALUES ('a','i','2026-01-01'),('b','i','2026-01-02');
CREATE TABLE progress(item_id,user_id,updated_at);
CREATE TABLE items(id,kind,library,show_id,season,episode,episode_end,absent_since);
INSERT INTO items VALUES ('i','episode','shows','s',1,2,NULL,NULL);
CREATE TABLE files(item_id,abs_path,size,mtime);
CREATE TABLE downloads(tmdb_id,kind,status,imported_paths,imported_at);
CREATE TABLE monitored(kind,tmdb_id,known_episodes);
INSERT INTO monitored VALUES ('show',9,'{"1":3}');
CREATE TABLE metadata_core(subject_kind,subject_id,tmdb_id);
INSERT INTO metadata_core VALUES ('show','s',9);
CREATE TABLE requests(id,status);
CREATE TABLE wanted(id TEXT PRIMARY KEY,request_id,kind,tmdb_id,imdb_id,title,year,season,episode,air_date,status,last_search_at,updated_at);
INSERT INTO wanted VALUES ('w',NULL,'episode',9,NULL,'Show',2026,1,2,'2025-12-01','available',NULL,1),
                          ('next',NULL,'episode',9,NULL,'Show',2026,1,3,'2025-12-02','wanted',NULL,1);
