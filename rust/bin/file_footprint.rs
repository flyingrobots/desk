//! Extract the bounded std.files calling convention from verified compiler IR.
//! Only direct invocation fields can supply graph addresses. Pure content can vary.
use super::Result;
use echo_edict_canonical::{
    CanonicalValueV1 as V, decode_canonical_cbor_v1 as decode,
    digest_canonical_value_bytes_v1 as digest,
};
use warp_core::{ExecutableOperationPackage, echo_operation_package_id_v1};

fn field<'a>(v: &'a V, k: &str) -> Result<&'a V> {
    if let V::Map(fields) = v {
        for (key, value) in fields {
            if matches!(key,V::Text(name) if name==k) {
                return Ok(value);
            }
        }
    }
    Err(format!("missing compiler field {k}").into())
}
fn text<'a>(v: &'a V, k: &str) -> Result<&'a str> {
    let V::Text(s) = field(v, k)? else {
        return Err("invalid compiler text".into());
    };
    Ok(s)
}
fn embedded(v: &V, k: &str) -> Result<V> {
    let V::Bytes(b) = field(v, k)? else {
        return Err("missing compiler bytes".into());
    };
    Ok(decode(b)?)
}
fn check_digest(reference: &V, hash: &[u8]) -> Result<()> {
    if field(reference, "digest")?
        != &V::Array(vec![V::Text("sha256".into()), V::Bytes(hash.to_vec())])
    {
        return Err("std.files digest mismatch".into());
    }
    Ok(())
}
fn selector(v: &V, key: &str) -> Result<()> {
    let base = field(v, "base")?;
    if text(v, "kind")? != "field"
        || text(v, "field")? != key
        || text(base, "kind")? != "local"
        || text(field(base, "ref")?, "id")? != "arg.0"
    {
        return Err("unresolved file footprint".into());
    }
    Ok(())
}

pub fn verify(raw: &[u8], report: &[u8]) -> Result<(&'static str, String)> {
    if raw.len() > 98304 || report.len() > 4096 {
        return Err("oversized file package".into());
    }
    let pin = digest("echo.operation-package/v1", &decode(raw)?)?;
    let report = decode(report)?;
    let subject = field(&report, "executableSubject")?;
    let body = embedded(subject, "bytes")?;
    check_digest(
        field(subject, "reference")?,
        &digest("echo.executable-subject/v1", &body)?,
    )?;
    check_digest(field(&report, "package")?, &pin)?;
    let package =
        ExecutableOperationPackage::prepare(raw, echo_operation_package_id_v1(raw).as_hash())?;
    if text(&report, "apiVersion")? != "echo.operation-package-verifier-report/v1"
        || text(&report, "outcome")? != "accepted"
        || text(&body, "apiVersion")? != "echo.executable-subject/v1"
        || text(field(&body, "applicationResultProjection")?, "id")?
            != package.operation_coordinate()
    {
        return Err("invalid file verification report".into());
    }
    for k in ["package", "applicationResultProjection", "targetIr"] {
        if field(&body, k)? != field(&report, k)? {
            return Err("file subject mismatch".into());
        }
    }
    let program = package
        .program()
        .as_effect_program()
        .ok_or("expected compiled file effects")?;
    let bundle = decode(program.compiled_program())?;
    let core = embedded(&bundle, "core_artifact")?;
    let V::Array(imports) = field(&core, "imports")? else {
        return Err("missing std.files".into());
    };
    let [import] = imports.as_slice() else {
        return Err("expected one file lawpack".into());
    };
    let reference = field(import, "ref")?;
    if text(reference, "id")? != "std.files@1"
        || text(&core, "coordinate")? != "std.files.program@1"
    {
        return Err("unexpected file module".into());
    }
    let manifest = include_str!(concat!(env!("STD_FILES"), "/vendor/files/manifest.sha256")).trim();
    check_digest(
        reference,
        &hex::decode(manifest.strip_prefix("sha256:").ok_or("invalid manifest")?)?,
    )?;
    let intent = field(field(&core, "intents")?, text(&bundle, "intent")?)?;
    let V::Array(nodes) = field(field(intent, "body")?, "nodes")? else {
        return Err("invalid file intent".into());
    };
    let mut effects = Vec::new();
    let mut bindings = std::collections::BTreeMap::new();
    let mut copied = false;
    for node in nodes {
        match text(node, "kind")? {
            "let" => {
                bindings.insert(text(field(node, "binding")?, "id")?, field(node, "value")?);
                continue;
            }
            "effect" => {}
            _ => return Err("unbounded file footprint".into()),
        }
        let input = field(node, "input")?;
        let effect = text(node, "effect")?;
        match effect {
            "files.read" => selector(input, "source")?,
            "files.link" => selector(input, "ancestry")?,
            "files.create" if text(input, "kind")? == "local" => {
                let record = bindings
                    .get(text(field(input, "ref")?, "id")?)
                    .ok_or("unresolved destination")?;
                let fields = field(record, "fields")?;
                for key in ["nodeId", "nodeType", "warpId", "atomType"] {
                    let expr = field(fields, key)?;
                    if text(expr, "field")? != key {
                        return Err("redirected file footprint".into());
                    }
                    selector(field(expr, "base")?, "destination")?;
                }
                copied = true;
            }
            "files.create" => selector(input, "destination")?,
            _ => return Err("unexpected file effect".into()),
        }
        effects.push(effect);
    }
    let access = match effects.as_slice() {
        ["files.read"] => "read",
        ["files.create", "files.link"] => "create",
        ["files.read", "files.create", "files.link"] if copied => "fork",
        ["files.read", "files.create", "files.link"] => "replace",
        _ => return Err("unsupported file footprint".into()),
    };
    Ok((access, hex::encode(pin)))
}
