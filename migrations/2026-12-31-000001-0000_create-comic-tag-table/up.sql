CREATE TABLE IF NOT EXISTS "t_comic_tag" (
    "f_comic_id" TEXT   PRIMARY KEY REFERENCES "t_comic" ("f_id") ON DELETE CASCADE,

    "f_tags"     TEXT[] NOT NULL
);
