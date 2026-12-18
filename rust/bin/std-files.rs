//! std.files host. Only the four packages compiled into this binary can run.
#![forbid(unsafe_code)]
mod file_effect;
mod file_footprint;
use file_effect::Operation;
use serde_json::{Value, json};
use std::io::{self, Read};
use warp_core::{
    AtomPayload, AttachmentValue, GraphStore, NodeKey, NodeRecord, TypeId, make_node_id,
    make_warp_id,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const NODE: TypeId = TypeId([0x5b; 32]);
const ATOM: TypeId = TypeId([0x5c; 32]);
fn ancestry(node: NodeKey) -> warp_core::EdgeId {
    warp_core::content_address_v1::slot_edge_id(node.warp_id, node.local_id, TypeId([0x5d; 32]))
}

macro_rules! report {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("STD_FILES"),
            "/",
            $name,
            "/verification-report.cbor"
        ))
    };
}

macro_rules! package {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("STD_FILES"),
            "/",
            $name,
            "/executable-operation-package.cbor"
        ))
    };
}

fn string<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing {key}").into())
}
fn path<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    let p = string(v, key)?;
    if p.len() > 240
        || p.contains(['\\', ':'])
        || p.chars().any(char::is_control)
        || p.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return Err("outside project file footprint".into());
    }
    Ok(p)
}

fn run(input: Value) -> Result<Value> {
    let custom = if let Some(artifact) = input.get("artifact") {
        let raw = hex::decode(string(artifact, "executable")?)?;
        let report = hex::decode(string(artifact, "report")?)?;
        let (access, pin) = file_footprint::verify(&raw, &report)?;
        if input.get("operations").is_none() {
            return Ok(
                json!({"packageId":pin,"signature":{"access":access,"lawpack":"std.files@1"}}),
            );
        }
        if string(artifact, "packageId")? != pin {
            return Err("file package identity mismatch".into());
        }
        Some((raw, access))
    } else {
        None
    };
    let actor = string(&input, "actor")?;
    let project = string(&input, "project")?;
    let warp_id = make_warp_id(project);
    let root = NodeKey {
        warp_id,
        local_id: make_node_id("std.files.root"),
    };
    let mut store = GraphStore::new(warp_id);
    store.insert_node(root.local_id, NodeRecord { ty: NODE });
    let mut history = input["history"]
        .as_array()
        .ok_or("missing project history")?
        .clone();
    let key = |p: &str, r: u64| NodeKey {
        warp_id,
        local_id: make_node_id(&format!("std.files/{p}/{r}")),
    };
    for row in &history {
        let node = key(
            path(row, "path")?,
            row["revision"].as_u64().ok_or("missing revision")?,
        );
        let parent = if row["parent"].is_object() {
            key(
                path(&row["parent"], "path")?,
                row["parent"]["revision"].as_u64().ok_or("invalid parent")?,
            )
        } else {
            root
        };
        if store.node(&parent.local_id).is_none() {
            return Err("missing attachment ancestor".into());
        }
        store.insert_node(node.local_id, NodeRecord { ty: NODE });
        store.insert_edge(
            node.local_id,
            warp_core::EdgeRecord {
                id: ancestry(node),
                from: node.local_id,
                to: parent.local_id,
                ty: TypeId([0x5d; 32]),
            },
        );
        store.set_node_attachment(
            node.local_id,
            Some(AttachmentValue::Atom(AtomPayload::new(
                ATOM,
                string(row, "text")?.to_owned().into(),
            ))),
        );
    }
    let operations = input["operations"]
        .as_array()
        .filter(|ops| (1..=16).contains(&ops.len()))
        .ok_or("invalid file transaction size")?;
    let mut results = Vec::new();
    let mut plans = Vec::new();
    // Bind every source, absence check and destination before executing the first effect.
    for (index, op) in operations.iter().enumerate() {
        let p = path(op, "path")?;
        let kind = string(op, "op")?;
        let (raw, access) = if let Some((raw, access)) = &custom {
            if operations.len() != 1 {
                return Err("expected one compiled file call".into());
            }
            (raw.as_slice(), *access)
        } else {
            let (raw, report): (&[u8], &[u8]) = match kind {
                "create" => (package!("create"), report!("create")),
                "read" => (package!("read"), report!("read")),
                "fork" => (package!("fork"), report!("fork")),
                "replace" => (package!("replace"), report!("replace")),
                _ => return Err("unknown std.files operation".into()),
            };
            (raw, file_footprint::verify(raw, report)?.0)
        };
        if kind != access {
            return Err("compiled file footprint mismatch".into());
        }
        let current = history.iter().rev().find(|f| f["path"] == p);
        let requested = op
            .get("revision")
            .map(|r| r.as_u64().ok_or("invalid revision"))
            .transpose()?;
        let origin = match requested {
            Some(r) => history
                .iter()
                .find(|f| f["path"] == p && f["revision"] == r),
            None => current,
        };
        let dst = if kind == "fork" {
            path(op, "destination")?
        } else {
            p
        };
        let (source, revision) = match access {
            "create" => (None, 1),
            "read" | "fork" | "replace" => {
                let old = origin.ok_or("unknown file revision")?;
                let r = old["revision"].as_u64().ok_or("invalid revision")?;
                let source = Some(key(p, r));
                match kind {
                    "read" => (source, r),
                    "fork" if requested.is_some() => (source, 1),
                    "replace" if requested.is_some() && current == origin => {
                        if old["owner"] != actor
                            && !input["delegated"]
                                .as_array()
                                .is_some_and(|paths| paths.iter().any(|item| item == p))
                        {
                            return Err("no authority to replace file".into());
                        }
                        (source, r.checked_add(1).ok_or("revision overflow")?)
                    }
                    _ => return Err("stale or missing revision".into()),
                }
            }
            _ => return Err("unknown std.files operation".into()),
        };
        if matches!(kind, "create" | "fork") && history.iter().any(|f| f["path"] == dst) {
            return Err("project file already exists".into());
        }
        let content = if matches!(kind, "create" | "replace") {
            string(op, "text")?
        } else {
            ""
        };
        if content.len() > 64000 {
            return Err("oversized file".into());
        }
        let destination = (kind != "read").then(|| key(dst, revision));
        let grant = *blake3::hash(&serde_json::to_vec(&json!([
            project,
            actor,
            input["basis"],
            input["invocation"],
            index,
            op
        ]))?)
        .as_bytes();
        let mut row = json!({"path":dst,"revision":revision,"op":kind});
        if let Some(node) = destination {
            row["node"] = json!(hex::encode(node.local_id.0));
            row["author"] = json!(actor);
            for field in ["creator", "owner"] {
                row[field] = if kind == "replace" {
                    origin.ok_or("missing origin")?[field].clone()
                } else {
                    json!(actor)
                };
            }
            if let Some(parent) = origin.filter(|_| kind != "create") {
                row["parent"] = json!({"path":p,"revision":parent["revision"]});
            }
            history.push(row.clone());
        }
        plans.push((
            Operation {
                package: raw.to_vec(),
                source,
                destination,
                content: content.to_owned(),
                grant,
            },
            row,
        ));
    }
    for (plan, mut row) in plans {
        let (text, digest) = plan.apply(&mut store, root)?;
        if row["op"] == "fork"
            && !history.iter().any(|f| {
                f["path"] == row["parent"]["path"]
                    && f["revision"] == row["parent"]["revision"]
                    && f["text"] == text
            })
            && !results.iter().any(|f: &Value| {
                f["path"] == row["parent"]["path"]
                    && f["revision"] == row["parent"]["revision"]
                    && f["text"] == text
            })
        {
            return Err("fork content differs from parent".into());
        }
        row["text"] = json!(text);
        row["patch"] = json!(digest);
        results.push(row);
    }
    Ok(json!(results))
}

fn main() -> Result<()> {
    let mut input = Vec::new();
    io::stdin().take(8388609).read_to_end(&mut input)?;
    if input.len() > 8388608 {
        return Err("file transaction input exceeds 8 MiB".into());
    }
    println!("{}", run(serde_json::from_slice(&input)?)?);
    Ok(())
}
