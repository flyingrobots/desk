use std::{env, error::Error, fs, io, path::PathBuf};

use echo_edict_canonical::{
    CanonicalValueV1 as Value, decode_canonical_cbor_v1 as decode,
    digest_canonical_value_bytes_v1 as digest, encode_canonical_cbor_v1 as encode,
};
use warp_core::edict_pure::{EvaluationError, EvaluationLimits, evaluate};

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

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(
        env::args_os()
            .nth(1)
            .ok_or_else(|| invalid("artifact directory required"))?,
    );
    let package = fs::read(dir.join("executable-operation-package.cbor"))?;
    let report = decode(&fs::read(dir.join("verification-report.cbor"))?)?;
    let pin = digest("echo.operation-package/v1", &decode(&package)?)?;
    let expected_binding = Value::Array(vec![
        Value::Text("sha256".into()),
        Value::Bytes(pin.to_vec()),
    ]);
    if field(&report, "outcome")? != &Value::Text("accepted".into())
        || field(field(&report, "package")?, "digest")? != &expected_binding
    {
        return Err(invalid("verification report does not accept this exact package").into());
    }
    println!(
        "verification=accepted operation_package_sha256={}",
        hex::encode(pin)
    );

    let limits = EvaluationLimits {
        max_package_bytes: 32_768,
        max_input_bytes: 4_194_304,
        max_steps: 8_388_608,
        max_allocated_bytes: 16_777_216,
        max_output_bytes: 4_194_304,
    };
    for (case, bytes, expected) in [
        ("valid_utf8", "λ🙂".as_bytes(), true),
        ("invalid_utf8", &[0xff][..], false),
    ] {
        let supplied = input(bytes)?;
        let value = evaluate(&package, pin, &supplied, limits)
            .map_err(|error| invalid(&format!("Echo refused {case}: {error:?}")))?;
        let repeated = evaluate(&package, pin, &supplied, limits)
            .map_err(|error| invalid(&format!("Echo refused repeated {case}: {error:?}")))?;
        if field(&decode(&value.output)?, "valid")? != &Value::Bool(expected) || value != repeated {
            return Err(invalid("literal oracle or repeat equality failed").into());
        }
        println!(
            "{case} valid={expected} steps={} allocated_bytes={} result_hex={} repeat=identical",
            value.steps,
            value.allocated_bytes,
            hex::encode(value.output),
        );
    }

    let bounded = input(&vec![b'a'; 1_048_576])?;
    let refused = evaluate(
        &package,
        pin,
        &bounded,
        EvaluationLimits {
            max_steps: 1_048_575,
            ..limits
        },
    );
    if refused != Err(EvaluationError::StepBudgetExceeded) {
        return Err(invalid(&format!("unexpected budget outcome: {refused:?}")).into());
    }
    println!("one_step_short=StepBudgetExceeded");
    Ok(())
}
