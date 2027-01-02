//! The authenticated owner and restricted integration clients have different
//! request vocabularies. Every integration operation rechecks the live policy.
use crate::{Vault, data, looks_sensitive, memory, retrieval::Selection};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

fn valid_client(name: &str) -> Result<()> {
    let mcp = name.strip_prefix("mcp:").is_some_and(|s| {
        (1..=60).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
    });
    ensure!(
        mcp || matches!(name, "browser" | "local-ai"),
        "Choose browser, local-ai or mcp:CLIENT"
    );
    Ok(())
}

pub(crate) fn mode(db: &Connection) -> Result<String> {
    Ok(db.query_row("SELECT privacy FROM metadata WHERE id=1", [], |r| r.get(0))?)
}

pub(crate) fn access(db: &Connection, project: i64, client: &str) -> Result<String> {
    let default = match client {
        "browser" => "write",
        "local-ai" => "read",
        _ => "deny",
    };
    Ok(db
        .query_row(
            "SELECT CASE WHEN expires IS NULL OR expires>unixepoch() THEN access ELSE 'deny' END
       FROM permissions WHERE project=? AND client=?",
            params![project, client],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| default.to_owned()))
}

pub(crate) fn allow_import(db: &Connection, project: i64, access: &str) -> Result<bool> {
    Ok(access=="write" && !db.prepare_cached(
            "SELECT 1 FROM category_exclusions WHERE project=? AND client='browser' AND kind='conversation'")?
            .exists([project])?)
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Scoped {
    Projects,
    ProjectInfo,
    Search {
        query: Option<String>,
        conversation: Option<i64>,
        kind: Option<String>,
        limit: Option<u32>,
        shareable_only: Option<bool>,
    },
    Context {
        budget: Option<u32>,
        level: Option<u8>,
        query: Option<String>,
        conversation: Option<i64>,
        #[serde(default)]
        exclude: Vec<i64>,
    },
    Propose {
        kind: String,
        content: String,
    },
    Import {
        title: String,
        source: String,
        format: String,
        data: String,
        sensitive: bool,
    },
}

fn supported(kind: &str) -> bool {
    matches!(
        kind,
        "identity"
            | "project"
            | "episode"
            | "working"
            | "file"
            | "decision"
            | "preference"
            | "relationship"
            | "attachment"
            | "conversation"
            | "memory"
    )
}

impl Vault {
    /// Read only the current profile when checking consent for an owner action.
    pub fn privacy_profile(&self) -> Result<String> {
        mode(&self.db)
    }

    pub(crate) fn permit(
        &self,
        project: i64,
        client: &str,
        access: &str,
        minutes: Option<u32>,
    ) -> Result<Value> {
        valid_client(client)?;
        crate::automation::bump(&self.db)?;
        ensure!(
            matches!(access, "read" | "write" | "deny" | "ask"),
            "Invalid access"
        );
        ensure!(
            minutes.is_none_or(|n| (1..=43200).contains(&n)),
            "Choose a duration of 1 to 43200 minutes"
        );
        ensure!(
            client != "local-ai" || access != "write",
            "Local AI is read-only"
        );
        if client.starts_with("mcp:") && matches!(access, "read" | "write") {
            ensure!(minutes.is_some(), "MCP requires an expiring grant");
        }
        let expires:Option<i64>=self.db.query_row(
            "INSERT INTO permissions(project,client,access,expires) VALUES(?1,?2,?3,unixepoch()+60*?4)
             ON CONFLICT(project,client) DO UPDATE SET access=excluded.access,expires=excluded.expires RETURNING expires",
            params![project,client,access,minutes],|r|r.get(0))?;
        Ok(json!({"project":project,"client":client,"access":access,"expires":expires}))
    }
    pub(crate) fn exclude(
        &self,
        project: i64,
        client: &str,
        conversation: Option<i64>,
        kind: Option<&str>,
        blocked: bool,
    ) -> Result<Value> {
        valid_client(client)?;
        let tx = self.db.unchecked_transaction()?;
        crate::automation::bump(&tx)?;
        match (conversation, kind) {
            (Some(id), None) => {
                ensure!(
                    tx.prepare("SELECT 1 FROM conversations WHERE id=? AND project=?")?
                        .exists([id, project])?,
                    "Unknown record in project"
                );
                let sql = if blocked {
                    "INSERT OR IGNORE INTO exclusions(conversation,client) VALUES(?,?)"
                } else {
                    "DELETE FROM exclusions WHERE conversation=? AND client=?"
                };
                tx.execute(sql, params![id, client])?;
            }
            (None, Some(kind)) if supported(kind) => {
                let sql = if blocked {
                    "INSERT OR IGNORE INTO category_exclusions(project,client,kind) VALUES(?,?,?)"
                } else {
                    "DELETE FROM category_exclusions WHERE project=? AND client=? AND kind=?"
                };
                tx.execute(sql, params![project, client, kind])?;
            }
            _ => bail!("Select one conversation or category"),
        }
        tx.commit()?;
        Ok(json!({"blocked":blocked}))
    }

    pub(crate) fn privacy(&self, profile: Option<&str>) -> Result<Value> {
        if let Some(profile) = profile {
            crate::automation::bump(&self.db)?;
            ensure!(
                matches!(profile, "standard" | "private_cloud" | "local_only"),
                "Unknown privacy profile"
            );
            self.db
                .execute("UPDATE metadata SET privacy=? WHERE id=1", [profile])?;
        }
        let grants=self.list("SELECT project,client,access,expires FROM permissions ORDER BY project,client",[],|r|Ok(json!({
            "project":r.get::<_,i64>(0)?,"client":r.get::<_,String>(1)?,"access":r.get::<_,String>(2)?,"expires":r.get::<_,Option<i64>>(3)?
        })))?;
        let exclusions=self.list("SELECT c.project,e.client,e.conversation,NULL FROM exclusions e JOIN conversations c ON c.id=e.conversation
                                 UNION ALL SELECT project,client,NULL,kind FROM category_exclusions ORDER BY 1,2",[],|r|Ok(json!({
            "project":r.get::<_,i64>(0)?,"client":r.get::<_,String>(1)?,"conversation":r.get::<_,Option<i64>>(2)?,"kind":r.get::<_,Option<String>>(3)?
        })))?;
        let (sensitive,memories):(i64,i64)=self.db.query_row("SELECT (SELECT count(*) FROM conversations WHERE sensitive=1),(SELECT count(*) FROM memories)",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
        let (handoffs, tokens): (i64, i64) = self.db.query_row(
            "SELECT confirmed_handoffs,confirmed_tokens FROM metadata WHERE id=1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(
            json!({"mode":mode(&self.db)?,"confirmed_handoffs":handoffs,"confirmed_tokens":tokens,"sensitive":sensitive,"memories":memories,"permissions":grants,"exclusions":exclusions}),
        )
    }

    /// Clients must bind this label from local configuration, never from model arguments.
    pub fn execute_as(&mut self, client: &str, mut request: Value) -> Result<Value> {
        valid_client(client)?;
        let project = request
            .as_object_mut()
            .context("Expected an object")?
            .remove("project")
            .and_then(|p| p.as_i64());
        let op: Scoped = serde_json::from_value(request)
            .map_err(|_| anyhow::anyhow!("Unsupported client operation"))?;
        // Authorize and query in one snapshot. If a read-to-write upgrade races
        // with a revocation, SQLite aborts the transaction instead of replaying.
        let tx = self.db.unchecked_transaction()?;
        let profile = mode(&tx)?;
        if profile == "local_only"
            && (client.starts_with("mcp:")
                || (client == "browser" && matches!(op, Scoped::Context { .. })))
        {
            bail!("Blocked by local-only policy");
        }
        if matches!(op, Scoped::Projects) {
            ensure!(client == "browser", "Project discovery denied");
            return self.list("SELECT p.id,p.name FROM projects p LEFT JOIN permissions a ON a.project=p.id AND a.client='browser'
              WHERE a.client IS NULL OR (a.access IN ('read','write') AND (a.expires IS NULL OR a.expires>unixepoch()))
              ORDER BY p.updated DESC,p.id DESC LIMIT 500",[],|r|{
                let id:i64=r.get(0)?;
                let mut name:String=r.get(1)?;
                if looks_sensitive(&name){name=format!("Private project {id}");}
                Ok(json!({"id":id,"name":name}))
            });
        }
        let project = project.context("Project required")?;
        let access = access(&tx, project, client)?;
        ensure!(
            matches!(access.as_str(), "read" | "write"),
            "No active permission"
        );
        data::project_exists(&tx, project)?;
        let result = match op {
            Scoped::Projects => unreachable!(),
            Scoped::ProjectInfo => {
                let name: String =
                    tx.query_row("SELECT name FROM projects WHERE id=?", [project], |r| {
                        r.get(0)
                    })?;
                let name = if looks_sensitive(&name) {
                    format!("Private project {project}")
                } else {
                    name
                };
                let mut info = json!({"id":project,"name":name,"access":access});
                if client == "browser" {
                    info["privacy"] = json!(profile);
                    info["can_import"] = json!(allow_import(&tx, project, &access)?);
                }
                info
            }
            Scoped::Search {
                query,
                conversation,
                kind,
                limit,
                shareable_only,
            } => {
                ensure!(
                    shareable_only != Some(false) && kind.as_deref().is_none_or(supported),
                    "Invalid search scope"
                );
                let limit = limit.unwrap_or(10);
                ensure!((1..=20).contains(&limit), "Search limit must be 1–20");
                let mut hits = self.retrieve(Selection {
                    project: Some(project),
                    conversation,
                    query: query.as_deref(),
                    client: Some(client),
                    kind: kind.as_deref(),
                    limit,
                    shareable_only: true,
                    excerpt: 300,
                    ..Default::default()
                })?;
                hits.retain(|h| {
                    ["title", "source", "excerpt"]
                        .iter()
                        .all(|k| !looks_sensitive(h[*k].as_str().unwrap_or_default()))
                });
                Value::Array(hits)
            }
            Scoped::Context {
                budget,
                level,
                query,
                conversation,
                exclude,
            } => {
                ensure!(exclude.len() <= 100, "Too many excluded items");
                self.prepare_context(
                    Selection {
                        project: Some(project),
                        conversation,
                        client: Some(client),
                        query: query.as_deref(),
                        ..Default::default()
                    },
                    budget.unwrap_or(500),
                    level.unwrap_or(2),
                    &exclude,
                )?
            }
            Scoped::Propose { kind, content } => {
                ensure!(
                    client.starts_with("mcp:") && access == "write",
                    "Write permission required"
                );
                data::label(&content, 8192)?;
                let fields = memory::Fields {
                    kind,
                    status: "suggested".into(),
                    content,
                    pinned: false,
                    sensitive: true,
                    confidence: 0,
                    expires: None,
                    tags: vec![client.into()],
                };
                fields.validate()?;
                ensure!(!tx.prepare("SELECT 1 FROM category_exclusions WHERE project=? AND client=? AND kind IN ('memory',?)")?
                        .exists(params![project, client, fields.kind])?,"Category disabled");
                // A duplicate proposal must not disclose an existing private fact,
                // its status or its ID, or modify any owner-confirmed information.
                if !tx
                    .prepare("SELECT 1 FROM conversations WHERE project=? AND digest=?")?
                    .exists(params![project, fields.digest(None)?])?
                {
                    memory::insert(&tx, project, None, fields)?;
                }
                json!({"accepted":true})
            }
            Scoped::Import {
                title,
                source,
                format,
                data: body,
                sensitive,
            } => {
                ensure!(
                    client == "browser" && access == "write" && format == "txt",
                    "Manual import denied"
                );
                data::label(&body, 128 << 10)?;
                let c = mnemos_importers::Conversation {
                    source,
                    title,
                    sensitive,
                    messages: vec![mnemos_importers::Message {
                        role: "unknown".into(),
                        content: body,
                        timestamp: None,
                    }],
                };
                ensure!(allow_import(&tx, project, &access)?, "Category disabled");
                data::insert(
                    &tx,
                    project,
                    c,
                    sensitive || profile == "private_cloud",
                    false,
                )?;
                data::touch(&tx, project)?;
                json!({"accepted":true})
            }
        };
        tx.commit()?;
        Ok(result)
    }
}
