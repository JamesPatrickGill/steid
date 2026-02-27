ALTER TABLE users ADD COLUMN personal_org_id TEXT REFERENCES orgs(id);
