CREATE TABLE IF NOT EXISTS "t_member_tag" (
    "f_member_id" TEXT   PRIMARY KEY REFERENCES "t_member" ("f_id") ON DELETE CASCADE,

    "f_tags"      TEXT[] NOT NULL
);
