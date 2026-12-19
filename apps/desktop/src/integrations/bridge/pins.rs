//! Draft pins use document revisions and a single undo checkpoint, never a separate server write.
use super::*;
pub(super) fn run(ed: Editor, q: &V, d: &commands::Document, rev: &str) -> ResultV {
    if q["op"] == "get_comments" {
        let mut out = micron_document::comments::list(&json!(d.backgrounds), q)?;
        out["revision"] = json!(rev);
        return Ok(out);
    }
    if q["revision"] != rev {
        return Err("Check comment permission and current revision".into());
    }
    let idx = |key: &str| {
        q[key]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("Invalid index")
    };
    let page = if q.get("page").is_some() {
        idx("page")?
    } else {
        d.page
    };
    let pins = &d.backgrounds.get(page).ok_or("Invalid page")?.comments;
    let action = q["action"].as_str().ok_or("Missing comment action")?;
    let id = if action == "create" {
        if q.get("thread").is_some() {
            return Err("Use reply for existing threads".into());
        }
        pins.len()
    } else {
        let i = idx("thread")?;
        pins.get(i).ok_or("Invalid thread")?;
        i
    };
    let root = format!("/backgrounds/{page}/comments");
    let path = format!("{root}/{id}");
    let point = || -> Result<[i64; 2], String> {
        let coord = |k: &str| {
            q[k].as_i64()
                .filter(|v| v.unsigned_abs() < 10_000_000)
                .ok_or("Invalid coordinates")
        };
        Ok([coord("x")?, coord("y")?])
    };
    let message = || -> ResultV {
        let body = q["body"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 8192)
            .ok_or("Expected non-empty body up to 8192 bytes")?;
        let author = String::from("Local");
        Ok(
            json!({"body":body,"author":if author.trim().is_empty(){"You"}else{&author},"time":comments::now()}),
        )
    };
    let steps = match action {
        "create" => {
            json!([{"op":"append","path":root,"value":{"point":point()?,"message":message()?,"replies":[],"resolved":false}}])
        }
        "reply" => {
            json!([{"op":"append","path":format!("{path}/replies"),"value":message()?},{"op":"set","path":format!("{path}/resolved"),"value":false}])
        }
        "resolve" | "reopen" => {
            json!([{"op":"set","path":format!("{path}/resolved"),"value":action=="resolve"}])
        }
        "move" => {
            json!([{"op":"set","path":format!("{path}/point"),"value":point()?}])
        }
        _ => return Err("Action not permitted".into()),
    };
    let mut out = execute(
        ed,
        &json!({"op":"editor_edit","revision":rev,"steps":steps}),
    )?;
    out["page"] = json!(page);
    out["thread"] = json!(id);
    Ok(out)
}
