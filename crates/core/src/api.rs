use crate::{Vault, retrieval::Selection};
use anyhow::{Result, ensure};
use mnemos_importers::Entry;
use rusqlite::{Params, Row, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Stats,
    AutomationStatus,
    PauseAutomation {
        id: i64,
    },
    Handoff(crate::handoff::Options),
    ClearHandoffs {
        project: i64,
        destination: String,
    },
    Privacy {
        mode: Option<String>,
    },
    Permit {
        project: i64,
        client: String,
        access: String,
        minutes: Option<u32>,
    },
    Exclude {
        project: i64,
        client: String,
        conversation: Option<i64>,
        kind: Option<String>,
        blocked: bool,
    },
    Projects,
    Project {
        name: String,
        aliases: Option<Vec<String>>,
    },
    Import {
        project: i64,
        title: String,
        data: String,
        format: Option<String>,
        source: Option<String>,
        #[serde(default)]
        sensitive: bool,
    },
    ImportFile {
        project: i64,
        path: PathBuf,
        format: String,
        #[serde(default)]
        sensitive: bool,
    },
    Conversation {
        conversation: i64,
    },
    Conversations {
        project: Option<i64>,
        limit: Option<u32>,
        offset: Option<u32>,
        source: Option<String>,
        since: Option<i64>,
    },
    Messages {
        conversation: i64,
        limit: Option<u32>,
        offset: Option<u32>,
    },
    MessagePosition {
        conversation: i64,
        message: i64,
    },
    Search {
        project: Option<i64>,
        query: Option<String>,
        limit: Option<u32>,
        offset: Option<u32>,
        #[serde(default)]
        shareable_only: bool,
        source: Option<String>,
        since: Option<i64>,
    },
    Context {
        project: i64,
        budget: Option<u32>,
        level: Option<u8>,
        query: Option<String>,
        conversation: Option<i64>,
        #[serde(default)]
        exclude: Vec<i64>,
    },
    FileSensitivity {
        file: i64,
        sensitive: bool,
    },
    Files {
        project: Option<i64>,
        limit: Option<u32>,
        offset: Option<u32>,
    },
    Extract {
        file: i64,
        path: PathBuf,
    },
    Move {
        conversation: i64,
        project: i64,
    },
    Sensitivity {
        conversation: i64,
        sensitive: bool,
    },
    Forget {
        conversation: i64,
    },
    ForgetFile {
        file: i64,
    },
    Backup {
        path: PathBuf,
    },
    Export {
        path: PathBuf,
        project: Option<i64>,
    },
    Portable {
        path: PathBuf,
        project: Option<i64>,
        kind: String,
    },
    VerifyPortable {
        path: PathBuf,
    },
    ImportPortable {
        path: PathBuf,
    },
    Reconstruct {
        path: PathBuf,
        directories: Vec<PathBuf>,
    },
    Incremental {
        path: PathBuf,
        base: PathBuf,
        project: Option<i64>,
    },
    VerifyIncremental {
        path: PathBuf,
        base: PathBuf,
    },
    ImportIncremental {
        path: PathBuf,
        base: PathBuf,
    },
    SplitPortable {
        path: PathBuf,
        directory: PathBuf,
        part_mib: u32,
    },
    JoinPortable {
        path: PathBuf,
        directory: PathBuf,
    },
    Memories {
        project: Option<i64>,
        limit: Option<u32>,
        offset: Option<u32>,
    },
    Memory {
        id: i64,
    },
    MemoryHistory {
        id: i64,
    },
    Verify,
}

fn page(limit: Option<u32>) -> Result<u32> {
    let limit = limit.unwrap_or(50);
    ensure!((1..=100).contains(&limit), "Invalid page size");
    Ok(limit)
}

impl Vault {
    pub(crate) fn list(
        &self,
        sql: &str,
        p: impl Params,
        mut map: impl FnMut(&Row<'_>) -> Result<Value>,
    ) -> Result<Value> {
        let mut stmt = self.db.prepare_cached(sql)?;
        let mut rows = stmt.query(p)?;
        let mut result = Vec::new();
        let mut bytes = 0;
        while let Some(r) = rows.next()? {
            let item = map(r)?;
            bytes += item["content"].as_str().map_or(0, str::len);
            result.push(item);
            if bytes >= 8 << 20 {
                break;
            }
        }
        Ok(Value::Array(result))
    }
    /// Local, trusted requests only. Webviews and extensions must use their own allowlists.
    pub fn execute(&mut self, request: Value) -> Result<Value> {
        use Request::*;
        if matches!(request["op"].as_str(), Some("remember" | "revise")) {
            return self.write_memory(request);
        }
        let req: Request =
            serde_json::from_value(request).map_err(|_| anyhow::anyhow!("Invalid request"))?;
        match req {
            AutomationStatus=>self.automation_status(),
            PauseAutomation{id}=>self.pause_automation(id),
            Privacy{mode}=>self.privacy(mode.as_deref()),
            Permit{project,client,access,minutes}=>self.permit(project,&client,&access,minutes),
            Exclude{project,client,conversation,kind,blocked}=>self.exclude(project,&client,conversation,kind.as_deref(),blocked),
            Handoff(opt)=>self.handoff(opt),
            ClearHandoffs{project,destination}=>self.clear_handoffs(project,&destination),
            Stats=>Ok(self.db.query_row("SELECT (SELECT count(*) FROM projects),(SELECT count(*) FROM conversations),
                (SELECT count(*) FROM messages),(SELECT count(*) FROM files),(SELECT page_count FROM pragma_page_count)*(SELECT page_size FROM pragma_page_size),last_backup,privacy FROM metadata",[],|r|Ok(json!({
                "projects":r.get::<_,i64>(0)?,"conversations":r.get::<_,i64>(1)?,"messages":r.get::<_,i64>(2)?,
                "files":r.get::<_,i64>(3)?,"bytes":r.get::<_,i64>(4)?,"last_backup":r.get::<_,Option<i64>>(5)?,"privacy":r.get::<_,String>(6)?
            })))?),
            Projects=>self.list("SELECT id,name,aliases,updated,(SELECT count(*) FROM conversations WHERE project=p.id),(SELECT count(*) FROM files WHERE project=p.id) FROM projects p ORDER BY updated DESC,id DESC",[],|r| Ok(json!({
                "id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"aliases":serde_json::from_str::<Vec<String>>(r.get_ref(2)?.as_str()?)?,
                "updated":r.get::<_,i64>(3)?,"conversations":r.get::<_,i64>(4)?,"files":r.get::<_,i64>(5)?
            }))),
            Project{name,aliases}=>self.project(&name,aliases),
            Import{project,title,data,format,source,sensitive}=>{
                let format=format.as_deref().unwrap_or("txt");
                ensure!(data.len()<=8<<20,"Paste exceeds 8 MiB. Import a file instead");
                self.ingest(project,sensitive,|emit|{
                    for mut c in mnemos_importers::parse(format,&title,data.as_bytes())?{
                        if matches!(format,"txt"|"md"|"transcript") && let Some(s)=&source {c.source=s.clone();}
                        emit(Entry::Conversation(c))?;
                    }
                    Ok(())
                })
            }
            ImportFile{project,path,format,sensitive}=>self.import_file(project,sensitive,&path,&format),
            Conversation{conversation}=>Ok(self.db.query_row(&format!("{THREAD} WHERE id=?"),[conversation],thread)?),
            Conversations{project,limit,offset,source,since}=>self.list(&format!("{THREAD} WHERE (?1 IS NULL OR project=?1) AND (?2 IS NULL OR source=?2 COLLATE NOCASE) AND (?3 IS NULL OR updated>=?3)
                ORDER BY updated DESC,id DESC LIMIT ?4 OFFSET ?5"),params![project,source,since,page(limit)?,offset.unwrap_or(0)],|r|Ok(thread(r)?)),
            Messages{conversation,limit,offset}=>self.list("SELECT id,role,content,timestamp FROM messages WHERE conversation=? ORDER BY id LIMIT ? OFFSET ?",
                params![conversation,page(limit)?,offset.unwrap_or(0)],|r|Ok(json!({
                    "id":r.get::<_,i64>(0)?,"role":r.get::<_,String>(1)?,"content":r.get::<_,String>(2)?,"timestamp":r.get::<_,Option<i64>>(3)?
                }))),
            MessagePosition{conversation,message}=>{
                let offset:i64=self.db.query_row("SELECT (SELECT count(*) FROM messages WHERE conversation=?1 AND id<?2) FROM messages WHERE conversation=?1 AND id=?2",[conversation,message],|r|r.get(0))?;
                Ok(json!({"offset":offset}))
            }
            Search{project,query,limit,offset,shareable_only,source,since}=>{
                ensure!(query.is_some() || project.is_some(),"Select a project or provide a search term");
                Ok(Value::Array(self.retrieve(Selection{project,query:query.as_deref(),limit:page(limit)?,offset:offset.unwrap_or(0),shareable_only,source:source.as_deref(),since,excerpt:300,..Default::default()})?))
            },
            Context{project,budget,level,query,conversation,exclude}=>self.context(project,budget.unwrap_or(500),level.unwrap_or(2),query.as_deref(),conversation,&exclude),
            FileSensitivity{file,sensitive}=>self.file_sensitivity(file,sensitive),
            Files{project,limit,offset}=>self.list("SELECT id,project,name,sha256,length(data),protected,conversation IS NOT NULL AND NOT protected,sensitive,version,stored_at,CASE WHEN NOT protected THEN conversation END
                FROM files JOIN blobs USING(sha256) WHERE (?1 IS NULL OR project=?1) ORDER BY id DESC LIMIT ?2 OFFSET ?3",
                params![project,page(limit)?,offset.unwrap_or(0)],|r|Ok(json!({
                    "id":r.get::<_,i64>(0)?,"project":r.get::<_,i64>(1)?,"name":r.get::<_,String>(2)?,"sha256":r.get::<_,String>(3)?,"size":r.get::<_,i64>(4)?,"protected":r.get::<_,bool>(5)?,"indexed":r.get::<_,bool>(6)?,
                    "sensitive":r.get::<_,bool>(7)?,"version":r.get::<_,i64>(8)?,"stored_at":r.get::<_,Option<i64>>(9)?,"conversation":r.get::<_,Option<i64>>(10)?
                }))),
            Extract{file,path}=>Ok(json!({"bytes":self.extract(file,&path)?})),
            Move{conversation,project}=>self.modify(conversation,Some(project),None),
            Sensitivity{conversation,sensitive}=>self.modify(conversation,None,Some(sensitive)),
            Forget{conversation}=>self.modify(conversation,None,None),
            ForgetFile{file}=>self.forget_file(file),
            Backup{path}=>Ok(json!({"bytes":self.backup(&path)?})),
            Export{path,project}=>Ok(json!({"bytes":self.export(project,&path)?})),
            Portable{path,project,kind}=>Ok(json!({"bytes":self.portable(&path,project,&kind)?})),
            VerifyPortable{path}=>self.verify_portable(&path),
            ImportPortable{path}=>self.import_portable(&path),
            Reconstruct{path,directories}=>self.reconstruct(&path,&directories),
            Incremental{path,base,project}=>Ok(json!({"bytes":self.incremental(&path,&base,project)?})),
            VerifyIncremental{path,base}=>self.verify_incremental(&path,&base),
            ImportIncremental{path,base}=>self.import_incremental(&path,&base),
            SplitPortable{path,directory,part_mib}=>self.split_portable(&path,&directory,part_mib),
            JoinPortable{path,directory}=>Ok(json!({"bytes":self.join_portable(&directory,&path)?})),
            Memories{project,limit,offset}=>self.memories(project,page(limit)?,offset.unwrap_or_default()),
            Memory{id}=>crate::memory::get(&self.db,id),
            MemoryHistory{id}=>self.memory_history(id),
            Verify=>{self.verify()?;Ok(json!({"ok":true}))}
        }
    }
}

const THREAD: &str = "SELECT id,project,title,source,updated,sensitive,
    (SELECT count(*) FROM messages WHERE conversation=c.id),
    (SELECT id FROM files WHERE conversation=c.id),EXISTS(SELECT 1 FROM memories WHERE id=c.id) FROM conversations c";
fn thread(r: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(
        json!({"id":r.get::<_,i64>(0)?,"project":r.get::<_,i64>(1)?,"title":r.get::<_,String>(2)?,
        "source":r.get::<_,String>(3)?,"updated":r.get::<_,i64>(4)?,"sensitive":r.get::<_,bool>(5)?,
        "messages":r.get::<_,i64>(6)?,"file_id":r.get::<_,Option<i64>>(7)?,"memory":r.get::<_,bool>(8)?}),
    )
}
