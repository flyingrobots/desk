// SPDX-License-Identifier: Apache-2.0
//! Experimental carrier using the frozen Gate 1 native host configuration.

mod frozen {
    #![allow(dead_code)]
    include!("../echo-handoff-restart/probe.rs");

    pub fn retain(wal: &Path, records: &Path) {
        let (mut host, worldline) = host(wal);
        let mut files = fs::read_dir(records)
            .expect("record directory")
            .map(|entry| entry.expect("record entry").path())
            .collect::<Vec<_>>();
        files.sort();
        for (index, file) in files.iter().enumerate() {
            let bytes = fs::read(file).expect("record bytes");
            let vars = encode_handoff(&bytes, &[]).expect("bounded evidence record");
            let occurrence = u8::try_from(index + 1).expect("bounded occurrence count");
            let grant = admission_ticket(occurrence);
            let envelope =
                occurred_eint_envelope(worldline, occurrence, blake3::hash(&vars).into(), &vars);
            let submission = host
                .app()
                .submit_intent_with_runtime_wal_ack(envelope)
                .expect("retain evidence via durable ingress");
            assert!(!submission.duplicate);
            host.stage_installed_contract_submission(submission.submission_id, &grant)
                .expect("stage isolated evidence marker");
            host.run_until_idle(4).expect("commit evidence marker");
            let IntentOutcome::Applied { receipt, .. } =
                host.app().observe_intent_outcome(&submission.submission_id)
            else {
                panic!("evidence marker did not commit");
            };
            println!(
                "{} {}",
                hex::encode(submission.submission_id),
                hex::encode(receipt.causal_receipt_ref.identity_digest())
            );
        }
    }

    pub fn recover(wal: &Path, index: &Path, output: &Path) {
        let (mut host, _) = host(wal);
        let before = host.runtime_wal().expect("recovered WAL").commits().len();
        let index = fs::read_to_string(index).expect("identity expectations");
        for (position, row) in index.lines().enumerate() {
            let (id, expected) = row.split_once(' ').expect("submission and receipt");
            let pin: Hash = hex::decode(id).expect("hex id").try_into().expect("hash");
            let disposition = host.app().observe_intent_outcome(&pin);
            let envelope = host
                .runtime()
                .witnessed_submission_envelope(&pin)
                .expect("retained ingress envelope");
            let IngressPayload::LocalIntent { intent_bytes, .. } = envelope.payload();
            let (op, vars) = echo_wasm_abi::unpack_intent_v1(intent_bytes).expect("EINT");
            assert_eq!(op, MUTATION_OP_ID);
            let (bytes, attachment) = split_handoff(vars).expect("record framing");
            assert!(attachment.is_empty());
            fs::write(output.join(format!("{position:03}.json")), bytes).expect("recovered bytes");
            let IntentOutcome::Applied { receipt, .. } = disposition else {
                panic!("committed marker disposition unavailable");
            };
            assert_eq!(
                hex::encode(receipt.causal_receipt_ref.identity_digest()),
                expected
            );
            assert_eq!(receipt.causal_receipt_ref.submission_id, pin);
            let gap = matches!(receipt.retained_evidence.as_slice(), [
                warp_core::RetainedEvidencePosture::MissingCoordinate { coordinate, .. }
            ] if coordinate.role == warp_core::RetainedEvidenceRole::ContractReceipt
                && coordinate.semantic_digest == receipt.tick_receipt_digest);
            assert!(gap);
            println!(
                "{id} material=recovered disposition=applied evidence=missing-contract-receipt"
            );
        }
        assert_eq!(
            host.runtime_wal().expect("recovered WAL").commits().len(),
            before
        );
        println!("committed_records_before={before} after={before}");
    }
}

fn main() {
    use std::{env, path::Path};
    let args: Vec<_> = env::args().collect();
    match args.as_slice() {
        [_, mode, wal, records] if mode == "retain" => {
            frozen::retain(Path::new(wal), Path::new(records));
        }
        [_, mode, wal, index, output] if mode == "recover" => {
            frozen::recover(Path::new(wal), Path::new(index), Path::new(output));
        }
        _ => panic!("usage: native retain WAL INPUT | native recover WAL INDEX OUTPUT"),
    }
}
