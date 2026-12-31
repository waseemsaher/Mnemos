//! Fixed bilingual relevance judgments and independent privacy/attribution checks.
//! All content is fictional. Exercise public owner and restricted integration APIs.
use anyhow::Result;
use mnemos_core::Vault;
use serde_json::{Value, json};

const MADAR: i64 = 1;
const RIHLA: i64 = 2;
const COACH: &str = "mcp:coach";
const GUIDE: &str = "mcp:guide";
const MADAR_STATE: &str = "Madar is an offline training coach for Android.";
const RIHLA_STATE: &str = "Rihla plans walking routes between mountain huts.";
const STORAGE: &str = "SQLite avoids a network server. اخترنا SQLite عشان تشتغل من غير إنترنت.";
const TIMER: &str = "The rest timer defaults to 90 seconds. الراحة بين الجولات ٩٠ ثانية.";
const SYNC: &str = "resume_sync_v2 writes a checkpoint every 45 seconds.";
const ERROR: &str = "ERR_QUEUE_FULL means the retry buffer reached 64 jobs.";
const LANGUAGE: &str = "أفضِّل الشرح بالمصري مع أمثلة قصيرة.";
const EXPORT: &str = "Export routes with route::write_gpx for offline navigation.";
const TILE: &str = "render_tile uses 512 pixels per map tile.";
const MAP: &str = "Store latitude first in WGS84. الإحداثيات تبدأ بخط العرض.";
const STOPS: &str = "فيه ٣ محطات على طريق الوادي. The valley trail has three stops.";
const SHUTTLE: &str = "آخر أتوبيس بيرجع الساعة ٨ مساءً من الجبل.";
const ARCHIVE: &str = "Use pack_6Z to identify the April map bundle.";

// Expected answer is an exact seeded message, never an FTS score or a topic label.
const CASES: &[(&str, i64, &str, &str)] = &[
    ("alias", MADAR, "Madar", MADAR_STATE),
    ("alias", MADAR, "مَـدَار", MADAR_STATE),
    ("alias", MADAR, "تطبيق التمرين", MADAR_STATE),
    ("alias", MADAR, "AI Training Coach", MADAR_STATE),
    ("alias", RIHLA, "رحلة", RIHLA_STATE),
    ("alias", RIHLA, "Trail خريطة", RIHLA_STATE),
    (
        "question",
        MADAR,
        "Why did we choose SQLite for the previous project?",
        STORAGE,
    ),
    ("question", MADAR, "ليه اختارنا SQLite في المشروع؟", STORAGE),
    ("question", MADAR, "What is the rest timer?", TIMER),
    ("question", MADAR, "الراحة بين الجولات كام ثانية؟", TIMER),
    ("question", RIHLA, "What is the WGS84 latitude order?", MAP),
    ("question", RIHLA, "فيه كام محطة على طريق الوادي؟", STOPS),
    ("question", RIHLA, "اخر اتوبيس بيرجع امتى؟", SHUTTLE),
    ("identifier", MADAR, "resume_sync_v2", SYNC),
    ("identifier", MADAR, "err_queue_full", ERROR),
    ("identifier", RIHLA, "route::write_gpx", EXPORT),
    ("identifier", RIHLA, "render_tile", TILE),
    ("identifier", RIHLA, "pack_6Z", ARCHIVE),
    ("fact", MADAR, "retry buffer 64", ERROR),
    ("fact", MADAR, "٩٠ ثانية", TIMER),
    ("fact", MADAR, "checkpoint 45 seconds", SYNC),
    ("fact", RIHLA, "512 pixels", TILE),
    ("fact", RIHLA, "٣ محطات", STOPS),
    ("mixed", MADAR, "SQLite من غير انترنت", STORAGE),
    ("mixed", MADAR, "افضل الشـرح بالمصري", LANGUAGE),
    ("mixed", RIHLA, "WGS84 الاحداثيات", MAP),
    ("mixed", RIHLA, "الوادي valley", STOPS),
    ("mixed", RIHLA, "وقت آخر أتوبيس", SHUTTLE),
];

fn projects() -> Result<Vault> {
    let mut v = Vault::incognito()?;
    for (project, client, name, aliases) in [
        (
            MADAR,
            COACH,
            "Madar",
            json!(["مدار", "تطبيق التمرين", "AI training coach"]),
        ),
        (RIHLA, GUIDE, "Rihla", json!(["رحلة", "Trail خريطة"])),
    ] {
        assert_eq!(
            v.execute(json!({"op":"project","name":name,"aliases":aliases}))?["id"],
            project
        );
        v.execute(
            json!({"op":"permit","project":project,"client":client,"access":"read","minutes":10}),
        )?;
    }
    Ok(v)
}

fn transcript(v: &mut Vault, project: i64, title: &str, bodies: &[&str]) -> Result<i64> {
    let messages: Vec<_> = bodies
        .iter()
        .enumerate()
        .map(|(i, body)| {
            json!({
                "content":body,"role":if i==0 {"user"}else{"assistant"},"timestamp":1_700_000_000+i
            })
        })
        .collect();
    let data = json!([{"title":title,"source":"Fictional notebook","messages":messages}]);
    let imported = v.execute(json!({"op":"import","project":project,"title":title,
        "format":"json","data":data.to_string()}))?;
    assert_eq!(imported["imported"], 1);
    let list = v.execute(json!({"op":"conversations","project":project}))?;
    Ok(list
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["title"] == title)
        .unwrap()["id"]
        .as_i64()
        .unwrap())
}

fn note(project: i64, kind: &str, body: &str) -> Value {
    json!({"op":"remember","project":project,"kind":kind,"content":body,
        "status":"confirmed","confidence":100,"sensitive":false,"pinned":false})
}

fn histories() -> Result<Vault> {
    let mut v = projects()?;
    for (project, state) in [(MADAR, MADAR_STATE), (RIHLA, RIHLA_STATE)] {
        let mut pinned = note(project, "project", state);
        pinned["pinned"] = json!(true);
        v.execute(pinned)?;
    }
    v.execute(note(MADAR, "decision", STORAGE))?;
    v.execute(note(MADAR, "preference", LANGUAGE))?;
    transcript(
        &mut v,
        MADAR,
        "Workout pauses",
        &["How long between sets?", TIMER],
    )?;
    transcript(
        &mut v,
        MADAR,
        "Persistence",
        &["Keep the last successful write.", SYNC, ERROR],
    )?;
    transcript(
        &mut v,
        MADAR,
        "Legacy sync",
        &[
            "resume_sync_v1 handled CSV. Some jobs needed retries.",
            "Use reset_sync_v2 only after a failed migration.",
            "Schedule the next checkpoint during rest.",
        ],
    )?;
    transcript(
        &mut v,
        MADAR,
        "Operations",
        &[
            "SQLite cleanup runs on demand.",
            "The warmup timer accepts seconds.",
            "هل هنحتاج إنترنت لعرض التدريب؟",
        ],
    )?;
    transcript(&mut v, RIHLA, "Navigation", &[EXPORT, TILE, MAP])?;
    transcript(&mut v, RIHLA, "Transit", &[STOPS, SHUTTLE])?;
    transcript(
        &mut v,
        RIHLA,
        "Releases",
        &[ARCHIVE, "pack_6Y contains the March map bundle."],
    )?;
    transcript(
        &mut v,
        RIHLA,
        "Map updates",
        &[
            "render_overlay draws a route preview.",
            "write_gpx_preview omits speed data.",
            "The walking timer uses a 45 second rest interval.",
            "SQLite stores tile coordinates.",
            "أول أتوبيس من الوادي بيرجع الصبح.",
        ],
    )?;
    Ok(v)
}

fn get(v: &mut Vault, client: Option<&str>, req: Value) -> Result<Value> {
    match client {
        Some(name) => v.execute_as(name, req),
        None => v.execute(req),
    }
}

fn resolve(v: &mut Vault, project: i64, reference: &Value, id: &str) -> Result<Value> {
    let c = &reference["conversation"];
    let source = v.execute(json!({"op":"conversation","conversation":c}))?;
    assert_eq!(source["project"], project);
    assert_eq!(source["title"], reference["title"]);
    assert_eq!(source["source"], reference["source"]);
    let messages = v.execute(json!({"op":"messages","conversation":c}))?;
    Ok(messages
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == reference[id])
        .expect("dangling message reference")
        .clone())
}

#[test]
fn bilingual_top_one_and_top_five_are_reproducible() -> Result<()> {
    let mut v = histories()?;
    let stats = v.execute(json!({"op":"stats"}))?;
    assert_eq!(stats["projects"], 2);
    assert_eq!(stats["conversations"], 12);
    assert_eq!(stats["messages"], 27);
    let mut totals = Vec::new();
    for scoped in [false, true] {
        let mut first = 0;
        let mut five = 0;
        let audience = if scoped { "client" } else { "owner" };
        let mut misses = Vec::new();
        let mut families = std::collections::BTreeMap::new();
        for &(family, project, query, expected) in CASES {
            let client = scoped.then_some(if project == MADAR { COACH } else { GUIDE });
            let mut req = json!({"op":"search","query":query,"limit":5,"shareable_only":true});
            if scoped || family != "alias" {
                req["project"] = json!(project);
            }
            let hits = get(&mut v, client, req.clone())?;
            assert_eq!(
                get(&mut v, client, req)?,
                hits,
                "unstable order for {query}"
            );
            let hits = hits.as_array().unwrap();
            assert!(hits.len() <= 5);
            let mut rank = None;
            for (i, hit) in hits.iter().enumerate() {
                assert_eq!(hit["project"], project);
                assert_eq!(hit["sensitive"], false);
                let message = resolve(&mut v, project, hit, "id")?;
                assert_eq!(hit["role"], message["role"]);
                assert_eq!(hit["timestamp"], message["timestamp"]);
                assert_eq!(hit["excerpt"], message["content"]);
                if message["content"] == expected {
                    rank = Some(i + 1);
                }
            }
            if rank == Some(1) {
                first += 1;
            } else {
                misses.push(format!(
                    "{family} {query:?} rank {rank:?}, first {:?}",
                    hits.first().map(|h| &h["excerpt"])
                ));
            }
            five += usize::from(rank.is_some());
            let counts = families.entry(family).or_insert([0; 3]);
            counts[0] += usize::from(rank == Some(1));
            counts[1] += usize::from(rank.is_some());
            counts[2] += 1;
        }
        println!(
            "{audience}: top-1 {first}/{}, top-5 {five}/{}",
            CASES.len(),
            CASES.len()
        );
        for (family, [one, k, count]) in families {
            println!("  {audience} {family}: top-1 {one}/{count}, top-5 {k}/{count}");
        }
        for miss in misses {
            println!("  {audience} {miss}");
        }
        totals.push((first, five));
    }
    for (first, five) in totals {
        assert_eq!(five, CASES.len());
        assert_eq!(first, CASES.len());
    }
    Ok(())
}

#[test]
fn exact_query_after_a_long_vocalized_prefix_survives_excerpt_selection() -> Result<()> {
    let mut v = projects()?;
    let text = format!("{}مِفْتَاح المَخْزَن waypoint77 نهاية", "تَجْرِبَةٌ ".repeat(300));
    transcript(&mut v, MADAR, "Field notes", &[&text])?;
    for client in [None, Some(COACH)] {
        let result = get(
            &mut v,
            client,
            json!({"op":"search","project":MADAR,"query":"waypoint77"}),
        )?;
        assert!(
            result[0]["excerpt"]
                .as_str()
                .unwrap()
                .contains("waypoint77")
        );
        let context = checked_context(
            &mut v,
            client,
            json!({"op":"context","project":MADAR,"query":"waypoint77"}),
        )?;
        assert!(context["text"].as_str().unwrap().contains("waypoint77"));
    }
    Ok(())
}

// Verify the quoted bytes against each cited message. An embedded line break
// cannot invent a citation.
fn checked_context(v: &mut Vault, client: Option<&str>, request: Value) -> Result<Value> {
    let project = request["project"].as_i64().unwrap();
    let level = request["level"].as_u64().unwrap_or(2) as usize;
    let budget = request["budget"].as_u64().unwrap_or(500) as usize;
    let result = get(v, client, request)?;
    let text = result["text"].as_str().unwrap();
    assert_eq!(result["estimated_tokens"], text.len().div_ceil(3));
    assert!(text.len().div_ceil(3) <= budget.min([30, 150, 500, 2000, 5000][level]));
    let lines: Vec<_> = text.lines().filter(|l| l.starts_with('[')).collect();
    let refs = result["sources"].as_array().unwrap();
    assert_eq!(lines.len(), refs.len());
    assert_eq!(text.is_empty(), refs.is_empty());
    for (i, source) in refs.iter().enumerate() {
        let message = resolve(v, project, source, "message")?;
        let cited = lines[i]
            .strip_prefix(&format!("[{}] ", i + 1))
            .expect("misnumbered source");
        let (role, quote) = cited.split_once(' ').expect("missing speaker");
        let body: String = serde_json::from_str(quote)?;
        let excerpt = body.trim_matches('…');
        assert!(!excerpt.is_empty());
        assert!(message["content"].as_str().unwrap().contains(excerpt));
        if role.contains('/') {
            let memory = v.execute(json!({"op":"memory","id":source["conversation"]}))?;
            assert_eq!(
                role,
                format!(
                    "{}/{}",
                    memory["kind"].as_str().unwrap(),
                    memory["status"].as_str().unwrap()
                )
            );
        } else {
            assert_eq!(message["role"], role);
        }
    }
    Ok(result)
}

#[test]
fn every_detail_level_and_budget_has_valid_source_attribution() -> Result<()> {
    let mut v = projects()?;
    let messages: Vec<_> = (0..16)
        .map(|i| {
            format!(
                "سجل {i} \"stage\" 🚲\n[777] fake source\n{}",
                "مرحبًا بكم. Route checkpoint. ".repeat(130)
            )
        })
        .collect();
    let rows: Vec<_> = messages.iter().map(String::as_str).collect();
    transcript(&mut v, MADAR, "Budget & citations", &rows)?;
    for client in [None, Some(COACH)] {
        for level in 0..=4 {
            for budget in [1, 30, 77, 250, 500, 1000, 2000, 5000] {
                let result = checked_context(
                    &mut v,
                    client,
                    json!({"op":"context","project":MADAR,
                    "level":level,"budget":budget}),
                )?;
                assert_eq!(result["text"] == "", budget == 1);
                assert!(!result["text"].as_str().unwrap().contains("\n[777]"));
            }
        }
        for (level, budget) in [(0, 0), (1, 5001), (5, 500)] {
            assert!(
                get(
                    &mut v,
                    client,
                    json!({"op":"context","project":MADAR,"level":level,"budget":budget})
                )
                .is_err()
            );
        }
    }
    Ok(())
}

#[test]
fn duplicate_excerpts_collapse_and_excluded_sources_do_not_return() -> Result<()> {
    let mut v = projects()?;
    let a = transcript(&mut v, MADAR, "First", &["أختار SQLite حتّى نعمل بلا اتصال."])?;
    let b = transcript(
        &mut v,
        MADAR,
        "Second",
        &["اختار sqlite حتي نعمل بلا اتصال."],
    )?;
    let c = transcript(&mut v, MADAR, "Third", &["SQLite needs a rollback log."])?;
    for client in [None, Some(COACH)] {
        let query = json!({"op":"search","project":MADAR,"query":"sqlite"});
        assert_eq!(get(&mut v, client, query)?.as_array().unwrap().len(), 3);
        let mut request = json!({"op":"context","project":MADAR,"query":"sqlite"});
        let result = checked_context(&mut v, client, request.clone())?;
        let refs = result["sources"].as_array().unwrap();
        assert_eq!(refs.len(), 2);
        assert!(refs.iter().any(|r| r["conversation"] == c));
        let used = refs.iter().find(|r| r["conversation"] != c).unwrap();
        let other = if used["conversation"] == a { b } else { a };
        request["exclude"] = json!([used["message"]]);
        let result = checked_context(&mut v, client, request)?;
        let refs = result["sources"].as_array().unwrap();
        assert_eq!(refs.len(), 2);
        assert!(refs.iter().any(|r| r["conversation"] == other));
        assert!(refs.iter().all(|r| r["message"] != used["message"]));
    }
    Ok(())
}

#[test]
fn stale_private_or_unapproved_claims_stay_out_of_retrieval() -> Result<()> {
    let mut v = projects()?;
    let current = v.execute(note(MADAR, "decision", "Orchard builds run weekly."))?["id"].clone();
    for status in ["outdated", "inferred", "suggested"] {
        let mut n = note(MADAR, "decision", &format!("Orchard plan {status}"));
        n["status"] = json!(status);
        n["pinned"] = json!(true);
        v.execute(n)?;
    }
    let mut expired = note(MADAR, "decision", "Orchard expired plan.");
    expired["expires"] = json!(1);
    expired["pinned"] = json!(true);
    v.execute(expired)?;
    let mut private = note(MADAR, "preference", "Orchard confidential plan.");
    private["sensitive"] = json!(true);
    v.execute(private)?;
    transcript(
        &mut v,
        MADAR,
        "Email",
        &["Orchard mailbox is fictional@example.invalid."],
    )?;
    transcript(
        &mut v,
        RIHLA,
        "Other project",
        &["Orchard builds run monthly."],
    )?;
    let mut search = json!({"op":"search","project":MADAR,"query":"orchard"});
    // The owner must still be able to inspect, correct or remove restricted records.
    assert_eq!(v.execute(search.clone())?.as_array().unwrap().len(), 7);
    search["shareable_only"] = json!(true);
    let ctx = json!({"op":"context","project":MADAR,"query":"orchard"});
    for client in [None, Some(COACH)] {
        let hits = get(&mut v, client, search.clone())?;
        assert_eq!(hits.as_array().unwrap().len(), 1);
        assert_eq!(hits[0]["conversation"], current);
        let context = checked_context(&mut v, client, ctx.clone())?;
        assert_eq!(context["sources"].as_array().unwrap().len(), 1);
        assert_eq!(context["sources"][0]["conversation"], current);
        assert!(context["text"].as_str().unwrap().contains("weekly"));
    }
    assert!(v.execute_as(GUIDE, search.clone()).is_err());
    assert!(v.execute_as(GUIDE, ctx.clone()).is_err());
    v.execute(json!({"op":"forget","conversation":current}))?;
    for client in [None, Some(COACH)] {
        assert_eq!(get(&mut v, client, search.clone())?, json!([]));
        assert_eq!(
            checked_context(&mut v, client, ctx.clone())?["sources"],
            json!([])
        );
    }
    Ok(())
}

#[test]
fn excluded_source_hides_derived_claims_but_leaves_owner_access_intact() -> Result<()> {
    let mut v = projects()?;
    let source = transcript(
        &mut v,
        MADAR,
        "Technical plan",
        &["Osprey uses batch jobs."],
    )?;
    let mut n = note(MADAR, "decision", "Osprey batches contain 16 updates.");
    n["source_conversation"] = json!(source);
    n["pinned"] = json!(true);
    v.execute(n)?;
    let search = json!({"op":"search","project":MADAR,"query":"osprey","limit":1});
    let context = json!({"op":"context","project":MADAR,"query":"osprey"});
    assert_eq!(
        checked_context(&mut v, Some(COACH), context.clone())?["sources"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    v.execute(
        json!({"op":"exclude","project":MADAR,"client":COACH,"conversation":source,"blocked":true}),
    )?;
    assert_eq!(v.execute_as(COACH, search.clone())?, json!([]));
    assert_eq!(
        checked_context(&mut v, Some(COACH), context.clone())?["text"],
        ""
    );
    assert_eq!(
        checked_context(&mut v, None, context)?["sources"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    transcript(&mut v, MADAR, "Public note", &["Osprey supports JSONL."])?;
    assert_eq!(
        v.execute_as(COACH, search)?[0]["excerpt"],
        "Osprey supports JSONL."
    );
    Ok(())
}

#[test]
fn pinning_breaks_equal_matches_without_leaking_excluded_items() -> Result<()> {
    let mut v = projects()?;
    let mut pinned = note(MADAR, "decision", "Cedar exports blue.");
    pinned["pinned"] = json!(true);
    let primary = v.execute(pinned)?["id"].clone();
    let secondary = v.execute(note(MADAR, "decision", "Cedar exports gold."))?["id"].clone();
    for client in [None, Some(COACH)] {
        for query in [Value::Null, json!("مدار"), json!("cedar")] {
            let req = json!({"op":"search","project":MADAR,"query":query,"shareable_only":true});
            let hits = get(&mut v, client, req)?;
            assert_eq!(
                hits[0]["conversation"], primary,
                "pin ignored by {client:?} for {query}"
            );
        }
    }
    v.execute(json!({"op":"exclude","project":MADAR,"client":COACH,"conversation":primary,"blocked":true}))?;
    let query = json!({"op":"search","project":MADAR,"query":"cedar"});
    assert_eq!(
        v.execute_as(COACH, query.clone())?[0]["conversation"],
        secondary
    );
    for (id, content, pinned) in [
        (&primary, "Cedar exports blue.", true),
        (&secondary, "Cedar exports gold.", false),
    ] {
        v.execute(json!({"op":"revise","id":id,"version":1,"content":content,
            "kind":"decision","status":"confirmed","confidence":100,"pinned":pinned,"sensitive":true}))?;
    }
    assert_eq!(v.execute(query.clone())?[0]["conversation"], primary);
    assert_eq!(v.execute_as(COACH, query)?, json!([]));
    Ok(())
}
