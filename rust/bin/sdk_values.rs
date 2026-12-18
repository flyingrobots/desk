//! Desk's JSON boundary for Echo's canonical values.
use super::{Value, decode, field, invalid, text};
use serde_json::{Value as Json, json};
use std::error::Error;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const SAFE_INTEGER: u64 = 9_007_199_254_740_991;

pub fn input(value: Json) -> Result<Value> {
    Ok(match value {
        Json::Bool(v) => Value::Bool(v),
        Json::Number(n) => Value::Integer(i128::from(
            n.as_u64()
                .filter(|n| *n <= SAFE_INTEGER)
                .ok_or_else(|| invalid("expected an exact unsigned integer"))?,
        )),
        Json::String(s) => Value::Bytes(s.into_bytes()),
        Json::Array(list) => Value::Array(list.into_iter().map(input).collect::<Result<_>>()?),
        Json::Object(map) => {
            if map.len() == 1 {
                if let Some(Json::String(s)) = map.get("$hex") {
                    return Ok(Value::Bytes(hex::decode(s)?));
                }
                if let Some(Json::String(s)) = map.get("$u64") {
                    return Ok(Value::Integer(i128::from(s.parse::<u64>()?)));
                }
            }
            Value::Map(
                map.into_iter()
                    .map(|(key, v)| Ok((text(&key), input(v)?)))
                    .collect::<Result<_>>()?,
            )
        }
        Json::Null => Value::Null,
    })
}

pub fn output(value: &Value) -> Result<Json> {
    Ok(match value {
        Value::Bool(v) => Json::Bool(*v),
        Value::Integer(n) => {
            let n = u64::try_from(*n)?;
            if n > SAFE_INTEGER {
                json!({"$u64":n.to_string()})
            } else {
                Json::from(n)
            }
        }
        Value::Text(s) => Json::String(s.clone()),
        Value::Bytes(bytes) => match std::str::from_utf8(bytes) {
            Ok(s) => Json::String(s.to_owned()),
            Err(_) => json!({"$hex":hex::encode(bytes)}),
        },
        Value::Array(list) => Json::Array(list.iter().map(output).collect::<Result<_>>()?),
        Value::Map(fields) => {
            let mut map = serde_json::Map::new();
            for (key, v) in fields {
                let Value::Text(key) = key else {
                    return Err(invalid("expected a record field").into());
                };
                map.insert(key.clone(), output(v)?);
            }
            Json::Object(map)
        }
        Value::Null => Json::Null,
    })
}

fn embedded(parent: &Value, key: &str) -> Result<Value> {
    let Value::Bytes(bytes) = field(parent, key)? else {
        return Err(invalid("missing embedded artifact").into());
    };
    Ok(decode(bytes)?)
}

// The signature is a discovery hint. Echo validates the actual input and projection.
pub fn interface(artifact: &Value) -> Result<Json> {
    let program = embedded(artifact, "program")?;
    let core = embedded(&program, "core_artifact")?;
    let Value::Text(intent) = field(&program, "intent")? else {
        return Err(invalid("missing intent").into());
    };
    let coordinate = format!("desk.tool@1.{intent}");
    if field(&core, "coordinate")? != &text("desk.tool@1")
        || field(artifact, "operation_coordinate")? != &text(&coordinate)
    {
        return Err(invalid("wrong Desk operation").into());
    }
    let Value::Array(imports) = field(&core, "imports")? else {
        return Err(invalid("missing SDK import").into());
    };
    let pin = option_env!("DESK_SDK_PIN").ok_or_else(|| invalid("SDK pin missing"))?;
    let expected = super::reference(
        hex::decode(pin)?
            .try_into()
            .map_err(|_| invalid("invalid SDK pin"))?,
    );
    let mut bound = false;
    for import in imports {
        if field(import, "kind")? == &text("lawpack") {
            let reference = field(import, "ref")?;
            if field(reference, "id")? != &text("desk.sdk@1")
                || field(reference, "digest")? != &expected
            {
                return Err(invalid("unexpected lawpack").into());
            }
            bound = true;
        }
    }
    if !bound {
        return Err(invalid("Desk SDK binding refused").into());
    }
    let operation = field(field(&core, "intents")?, intent)?;
    let types = field(&core, "types")?;
    let describe = |key| -> Result<Json> {
        let ty = field(operation, key)?;
        let Value::Text(name) = ty else {
            return Err(invalid("missing interface type").into());
        };
        let name = name.strip_prefix("desk.tool@1.").unwrap_or(name);
        output(field(types, name).unwrap_or(ty))
    };
    Ok(json!({"operation":coordinate,"input":describe("input")?,"output":describe("output")?}))
}
