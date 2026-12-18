use std::{error::Error, io, io::Read};

use echo_edict_canonical::{
    CanonicalValueV1 as Value, decode_canonical_cbor_v1 as decode,
    digest_canonical_value_bytes_v1 as digest, encode_canonical_cbor_v1 as encode,
};
use warp_core::edict_pure::{EvaluationLimits, evaluate};
mod sdk_values;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a Value, io::Error> {
    let Value::Map(entries) = value else {
        return Err(invalid("expected a map"));
    };
    entries
        .iter()
        .find_map(|(name, value)| match name {
            Value::Text(name) if name == key => Some(value),
            _ => None,
        })
        .ok_or_else(|| invalid(key))
}

fn input(bytes: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(encode(&Value::Map(vec![(
        Value::Text("bytes".into()),
        Value::Bytes(bytes.to_vec()),
    )]))?)
}

fn text(value: &str) -> Value {
    Value::Text(value.into())
}

fn reference(hash: [u8; 32]) -> Value {
    Value::Array(vec![text("sha256"), Value::Bytes(hash.to_vec())])
}

fn read_request() -> Result<Vec<u8>, io::Error> {
    const LIMIT: u64 = 256 * 1024;
    let mut bytes = Vec::new();
    io::stdin().take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(invalid("Echo request aperture exceeded"));
    }
    Ok(bytes)
}

fn verify(artifact: &Value, report: &[u8], sdk: bool) -> Result<[u8; 32], Box<dyn Error>> {
    let report = decode(report)?;
    let pin = digest("echo.operation-package/v1", artifact)?;
    let subject = field(&report, "executableSubject")?;
    let Value::Bytes(body) = field(subject, "bytes")? else {
        return Err(invalid("missing executable subject").into());
    };
    let body = decode(body)?;
    let coordinate = field(artifact, "operation_coordinate")?;
    if field(artifact, "schema")? != &text("echo.operation-package/v1")
        || field(artifact, "package_kind")? != &text("compiler-produced-bounded-pure/v1")
        || (!sdk && coordinate != &text("jedit.text.replace_range@1.replaceRange"))
        || field(&report, "apiVersion")? != &text("echo.operation-package-verifier-report/v1")
        || field(&body, "apiVersion")? != &text("echo.executable-subject/v1")
        || field(&report, "outcome")? != &text("accepted")
        || field(field(&report, "package")?, "digest")? != &reference(pin)
        || field(field(subject, "reference")?, "digest")?
            != &reference(digest("echo.executable-subject/v1", &body)?)
        || field(field(&body, "applicationResultProjection")?, "id")? != coordinate
    {
        return Err(invalid("Echo report or pure-operation binding refused").into());
    }
    for key in ["package", "targetIr", "applicationResultProjection"] {
        if field(&report, key)? != field(&body, key)? {
            return Err(invalid("Echo executable subject reference mismatch").into());
        }
    }
    Ok(pin)
}

fn run() -> Result<(), Box<dyn Error>> {
    let bytes = read_request()?;
    let request = std::str::from_utf8(&bytes)?;
    let mut lines = request.lines();
    let mode = lines.next().ok_or_else(|| invalid("missing mode"))?;
    let package = hex::decode(lines.next().ok_or_else(|| invalid("missing package"))?)?;
    let report = hex::decode(lines.next().ok_or_else(|| invalid("missing report"))?)?;
    let sdk = matches!(mode, "verify-sdk" | "run-sdk");
    let max_package_bytes = if sdk { 98_304 } else { 24_576 };
    if package.len() > max_package_bytes || report.len() > 4096 {
        return Err(invalid("Echo artifact aperture exceeded").into());
    }
    let artifact = decode(&package)?;
    let pin = verify(&artifact, &report, sdk)?;
    let signature = if sdk {
        Some(sdk_values::interface(&artifact)?)
    } else {
        None
    };
    let identity = hex::encode(pin);
    match mode {
        "verify" if lines.next().is_none() => println!("{identity}"),
        "verify-sdk" if lines.next().is_none() => println!(
            "{}",
            serde_json::json!({"packageId":identity,"signature":signature})
        ),
        "run" | "run-sdk" => {
            if lines.next() != Some(identity.as_str()) {
                return Err(invalid("package differs from the retained Desk pin").into());
            }
            let raw = lines.next().ok_or_else(|| invalid("missing input"))?;
            let payload = if sdk {
                encode(&sdk_values::input(serde_json::from_str(raw)?)?)?
            } else {
                input(&hex::decode(raw)?)?
            };
            if payload.len() > 16_400 || lines.next().is_some() {
                return Err(invalid("tool input exceeds its aperture").into());
            }
            let result = evaluate(
                &package,
                pin,
                &payload,
                EvaluationLimits {
                    max_package_bytes,
                    max_input_bytes: 16_400,
                    max_steps: 131_072,
                    max_allocated_bytes: 1_048_576,
                    max_output_bytes: if sdk { 16_384 } else { 64 },
                },
            )
            .map_err(|error| invalid(&format!("Echo evaluation refused ({error:?})")))?;
            let decoded = decode(&result.output)?;
            if sdk {
                println!(
                    "{}",
                    serde_json::json!({"result":sdk_values::output(&decoded)?,"steps":result.steps,"allocatedBytes":result.allocated_bytes})
                );
                return Ok(());
            }
            let Value::Map(fields) = &decoded else {
                return Err(invalid("invalid public output shape").into());
            };
            let Value::Bool(valid) = field(&decoded, "valid")? else {
                return Err(invalid("invalid public result Boolean").into());
            };
            if fields.len() != 1 {
                return Err(invalid("unexpected public result fields").into());
            }
            println!(
                "{{\"valid\":{valid},\"steps\":{},\"allocatedBytes\":{}}}",
                result.steps, result.allocated_bytes
            );
        }
        _ => return Err(invalid("unsupported pure-operation request").into()),
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
