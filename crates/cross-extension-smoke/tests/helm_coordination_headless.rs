//! Cross-module proof for the Helm Coordination Layer M0.
//!
//! Atelier owns the narrated example. Arena imports it and asserts the boundary
//! against existing Helm contracts.

use std::{collections::BTreeSet, sync::Arc};

use application_storage::AppConfig;
use helm_coordination_headless::{
    AGENT_COUNT, CROWD_USER_COUNTS, CoordinationEventKind, CrowdConsensusRun, DYNAMIC_USER_LIMIT,
    GateOutcome, HUMAN_COUNT, HeadlessCoordinationRun, ParticipantKind, StaticCoordinationFeed,
    dynamic_user_script, readiness_payload_hash, readiness_receipt_family, readiness_record_kind,
};
use helm_module_contracts::HelmModuleState;
use helm_operator_control::{
    AdapterReceiptStatus, AuthorityEffect, EvidenceReadinessStatus, JobVerdict,
    OperatorControlModule, OperatorLedgerRecordKind, ReceiptFamily,
};
use serde_json::Value;

#[test]
fn atelier_headless_coordination_run_builds_live_helm_readiness() {
    let first = HeadlessCoordinationRun::scripted_burst();
    let second = HeadlessCoordinationRun::scripted_burst();

    assert_eq!(first.event_trace(), second.event_trace());
    assert_eq!(first.participants, second.participants);
    assert_eq!(first.contributions, second.contributions);
    assert_eq!(first.prepared_proposals, second.prepared_proposals);
    assert_eq!(first.admitted_fact_ids, second.admitted_fact_ids);
    assert_eq!(first.readiness_snapshot(), second.readiness_snapshot());
    assert_eq!(first.markdown_report(), second.markdown_report());
    assert_eq!(first.jsonl_timeline(), second.jsonl_timeline());
    assert_eq!(first.gate_outcome, GateOutcome::Approved);
    assert_eq!(first.participants.len(), HUMAN_COUNT + AGENT_COUNT);
    assert_eq!(
        first
            .participants
            .iter()
            .filter(|participant| participant.kind == ParticipantKind::Human)
            .count(),
        HUMAN_COUNT
    );
    assert_eq!(
        first
            .participants
            .iter()
            .filter(|participant| participant.kind == ParticipantKind::Agent)
            .count(),
        AGENT_COUNT
    );
    assert_eq!(first.contributions.len(), HUMAN_COUNT + AGENT_COUNT);
    assert!(
        first
            .contributions
            .iter()
            .all(|contribution| contribution.signed
                && contribution.provenance == format!("signed://{}", contribution.participant_id))
    );

    for (expected_sequence, event) in (1_u64..).zip(first.events.iter()) {
        assert_eq!(event.sequence, expected_sequence);
    }

    let event_kinds: Vec<_> = first.events.iter().map(|event| event.kind).collect();
    assert_eq!(
        event_kinds.first(),
        Some(&CoordinationEventKind::SessionOpened)
    );
    let tail_start = 1 + HUMAN_COUNT + AGENT_COUNT;
    assert!(
        event_kinds[1..tail_start]
            .iter()
            .all(|kind| *kind == CoordinationEventKind::ContributionRecorded)
    );
    assert_eq!(
        &event_kinds[tail_start..],
        [
            CoordinationEventKind::Mixed,
            CoordinationEventKind::Matched,
            CoordinationEventKind::FormationCheckpoint,
            CoordinationEventKind::GateRequested,
            CoordinationEventKind::GateDecision,
            CoordinationEventKind::ConvergeProposalPrepared,
            CoordinationEventKind::ConvergeAdmissionRecorded,
            CoordinationEventKind::ReadinessSnapshot,
        ]
        .as_slice()
    );

    let contribution_events: Vec<_> = first
        .events
        .iter()
        .filter(|event| event.kind == CoordinationEventKind::ContributionRecorded)
        .collect();
    assert_eq!(contribution_events.len(), HUMAN_COUNT + AGENT_COUNT);
    assert!(contribution_events.iter().all(|event| {
        event.payload.get("signed").and_then(Value::as_bool) == Some(true)
            && event
                .payload
                .get("suggestion_only")
                .and_then(Value::as_bool)
                == Some(true)
    }));
    let arrival_batches: BTreeSet<_> = contribution_events
        .iter()
        .filter_map(|event| event.payload.get("arrival_batch").and_then(Value::as_u64))
        .collect();
    assert!(
        arrival_batches.len() > 1,
        "fixture should simulate more than one concurrent arrival batch"
    );
    let ordering_keys: Vec<_> = contribution_events
        .iter()
        .map(|event| {
            event
                .payload
                .get("ordering_key")
                .and_then(Value::as_str)
                .expect("contribution event records an ordering key")
                .to_string()
        })
        .collect();
    let mut sorted_ordering_keys = ordering_keys.clone();
    sorted_ordering_keys.sort();
    assert_eq!(
        ordering_keys, sorted_ordering_keys,
        "concurrent arrivals must replay in deterministic ordering-key order"
    );
    assert_eq!(
        contribution_events
            .iter()
            .filter(|event| event
                .payload
                .get("participant_kind")
                .and_then(Value::as_str)
                == Some("human"))
            .count(),
        HUMAN_COUNT
    );
    assert_eq!(
        contribution_events
            .iter()
            .filter(|event| event
                .payload
                .get("participant_kind")
                .and_then(Value::as_str)
                == Some("agent"))
            .count(),
        AGENT_COUNT
    );

    let proposal_event = first
        .events
        .iter()
        .find(|event| event.kind == CoordinationEventKind::ConvergeProposalPrepared)
        .expect("timeline prepares proposals for Converge admission");
    assert_eq!(
        proposal_event
            .payload
            .get("proposal_ids")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(first.prepared_proposals.len())
    );
    assert_eq!(
        proposal_event
            .payload
            .get("promoted_facts")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(0)
    );

    let admission_event = first
        .events
        .iter()
        .find(|event| event.kind == CoordinationEventKind::ConvergeAdmissionRecorded)
        .expect("approved gate records a Converge admission outcome");
    assert_eq!(
        admission_event
            .payload
            .get("admitted_fact_ids")
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(first.admitted_fact_ids.len())
    );
    assert!(
        !first.admitted_fact_ids.is_empty(),
        "approved scenario should expose final facts admitted through Converge"
    );
    assert_eq!(
        admission_event.payload.get("promoted_facts"),
        None,
        "admission records Converge fact ids without giving Helm a fact mutation field"
    );

    let snapshot = first.readiness_snapshot();
    let timeline_receipt = first
        .events
        .last()
        .and_then(|event| event.payload.get("receipt_id"))
        .and_then(Value::as_str)
        .expect("readiness event records a receipt id");
    assert_eq!(timeline_receipt, snapshot.packet.adapter_receipt_id);
    assert!(!snapshot.packet.authorizes_domain_action);
    assert_eq!(
        snapshot.packet.adapter_status,
        AdapterReceiptStatus::Succeeded
    );
    assert_eq!(snapshot.packet.subject_ref, first.session_id);
    assert_eq!(snapshot.packet.domain_hint, "helm-coordination.headless");
    assert_eq!(snapshot.packet.verdict, Some(JobVerdict::Satisfied));
    assert_eq!(snapshot.packet.evidence_status.len(), 6);
    assert!(
        snapshot
            .packet
            .evidence_status
            .iter()
            .all(|evidence| { evidence.status == EvidenceReadinessStatus::Present })
    );
    assert!(
        snapshot
            .packet
            .evidence_status
            .iter()
            .filter(|evidence| evidence.clause_key != "converge_admission_outcome")
            .all(|evidence| evidence.fact_ids.is_empty())
    );
    let admission_evidence = snapshot
        .packet
        .evidence_status
        .iter()
        .find(|evidence| evidence.clause_key == "converge_admission_outcome")
        .expect("readiness packet records Converge admission outcome");
    assert_eq!(admission_evidence.fact_ids, first.admitted_fact_ids);
    assert!(
        snapshot
            .packet
            .verifier_forbidden_actions
            .iter()
            .any(|action| action == "do not infer app domain authority from Helm readiness")
    );
    assert_eq!(snapshot.ledger_entries.len(), 1);
    let ledger_entry = &snapshot.ledger_entries[0];
    assert_eq!(
        readiness_record_kind(&snapshot),
        OperatorLedgerRecordKind::JobReadinessPacket
    );
    assert_eq!(ledger_entry.payload_hash, readiness_payload_hash(&snapshot));
    assert_eq!(ledger_entry.sequence, 1);
    assert_eq!(ledger_entry.source_ref, snapshot.packet.packet_id);
    assert_eq!(
        ledger_entry.backlink_ids,
        vec![timeline_receipt.to_string()]
    );
    assert_eq!(ledger_entry.authority_effect, AuthorityEffect::None);
    assert_eq!(ledger_entry.package_id, snapshot.packet.package_id);
    assert_eq!(ledger_entry.truth_version, snapshot.packet.truth_version);
    assert_eq!(ledger_entry.domain_hint, snapshot.packet.domain_hint);
    assert_eq!(readiness_receipt_family(&snapshot), ReceiptFamily::Common);

    let shell_module = OperatorControlModule::new(AppConfig::default());
    let shell_status = shell_module.readiness_status();
    assert_eq!(shell_module.module_state(), HelmModuleState::ShellDefault);
    assert_eq!(shell_status.state, HelmModuleState::ShellDefault);
    assert!(!shell_module.module_state().is_live());
    assert_eq!(
        shell_status.missing_live_requirements,
        vec![
            "process_receipt".to_string(),
            "integrity_proof".to_string(),
            "adapter_receipt".to_string(),
            "axiom_report".to_string()
        ]
    );
    assert_eq!(
        HeadlessCoordinationRun::shell_module_state(),
        HelmModuleState::ShellDefault
    );

    let live_module = OperatorControlModule::new(AppConfig::default())
        .with_live_readiness_feed(Arc::new(StaticCoordinationFeed::from_run(&first)));
    let live_status = live_module.readiness_status();
    assert_eq!(live_module.module_state(), HelmModuleState::Live);
    assert_eq!(live_status.state, HelmModuleState::Live);
    assert_eq!(first.live_module_state(), HelmModuleState::Live);
    assert!(
        live_status
            .live_requirements
            .contains(&"readiness_feed".to_string())
    );
    assert!(live_status.missing_live_requirements.is_empty());
}

#[test]
fn humans_as_suggestors_rejects_direct_fact_mutation() {
    let mut run = HeadlessCoordinationRun::scripted_burst();
    let before_rejection = run.event_trace();
    let error = run
        .reject_direct_fact_mutation("human-001")
        .expect_err("coordination must not directly mutate governed context");

    assert!(error.contains("Converge alone promotes facts"));
    assert_eq!(
        run.event_trace(),
        before_rejection,
        "rejected direct mutation must not append side effects"
    );
    assert!(
        run.events.iter().all(|event| {
            !matches!(event.payload.get("promoted_facts"), Some(Value::Array(facts)) if !facts.is_empty())
        }),
        "coordination events may prepare proposals, but must not promote facts"
    );
}

#[test]
fn atelier_outputs_explain_the_same_receipted_timeline() {
    let run = HeadlessCoordinationRun::scripted_burst();
    let markdown = run.markdown_report();
    let jsonl = run.jsonl_timeline();
    let parsed_jsonl: Vec<Value> = jsonl
        .lines()
        .map(|line| serde_json::from_str(line).expect("timeline line is JSON"))
        .collect();

    assert!(markdown.contains("Helm Coordination Headless Scenario"));
    assert!(markdown.contains("shell module state: ShellDefault"));
    assert!(markdown.contains("live module state with feed: Live"));
    assert!(
        markdown.contains("Converge handoff: proposals prepared, facts admitted through Converge")
    );
    assert!(markdown.contains("## Admitted Facts"));
    assert!(markdown.contains(&format!(
        "receipt: `{}`",
        run.readiness_snapshot().packet.adapter_receipt_id
    )));
    assert_eq!(parsed_jsonl.len(), run.events.len());
    for (parsed, event) in parsed_jsonl.iter().zip(run.events.iter()) {
        assert_eq!(
            parsed.get("sequence").and_then(Value::as_u64),
            Some(event.sequence)
        );
        assert_eq!(parsed.get("payload"), Some(&event.payload));
    }
    assert!(jsonl.contains("\"kind\":\"formation-checkpoint\""));
    assert!(jsonl.contains("\"kind\":\"gate-decision\""));
    assert!(jsonl.contains("\"kind\":\"converge-admission-recorded\""));
    assert!(jsonl.contains("\"authorizes_domain_action\":false"));
}

#[test]
fn gate_reject_and_timeout_variants_block_converge_admission() {
    for (gate_outcome, verdict) in [
        (GateOutcome::Rejected, JobVerdict::Blocked),
        (GateOutcome::TimedOut, JobVerdict::Exhausted),
    ] {
        let run = HeadlessCoordinationRun::scripted_burst_with_gate(gate_outcome);
        let snapshot = run.readiness_snapshot();

        assert_eq!(run.gate_outcome, gate_outcome);
        assert!(run.prepared_proposals.is_empty());
        assert!(run.admitted_fact_ids.is_empty());
        assert!(
            !run.events
                .iter()
                .any(|event| event.kind == CoordinationEventKind::ConvergeAdmissionRecorded)
        );

        let proposal_event = run
            .events
            .iter()
            .find(|event| event.kind == CoordinationEventKind::ConvergeProposalPrepared)
            .expect("blocked gate still records a Converge handoff decision");
        assert_eq!(
            proposal_event
                .payload
                .get("withheld_reason")
                .and_then(Value::as_str),
            Some(gate_outcome.as_str())
        );

        assert!(!snapshot.packet.authorizes_domain_action);
        assert_eq!(
            snapshot.packet.adapter_status,
            AdapterReceiptStatus::Rejected
        );
        assert_eq!(snapshot.packet.verdict, Some(verdict));
        assert!(snapshot.packet.evidence_status.iter().any(|evidence| {
            evidence.clause_key == "converge_admission_outcome"
                && evidence.status == EvidenceReadinessStatus::Blocked
                && evidence.fact_ids.is_empty()
        }));
        assert!(
            run.markdown_report()
                .contains("Converge handoff: blocked before admission, no facts admitted")
        );
    }
}

#[test]
fn crowd_consensus_usecase_scales_and_compares_with_strict_script() {
    let strict = HeadlessCoordinationRun::scripted_burst();
    let full_script = dynamic_user_script(7_001);
    let alternate_script = dynamic_user_script(7_002);

    assert_eq!(full_script.len(), DYNAMIC_USER_LIMIT);
    assert_ne!(
        full_script, alternate_script,
        "dynamic user scripts should vary when the seed changes"
    );

    for user_count in CROWD_USER_COUNTS {
        let first = CrowdConsensusRun::scripted(user_count, 7_001).expect("supported crowd scale");
        let second = CrowdConsensusRun::scripted(user_count, 7_001).expect("supported crowd scale");
        let varied = CrowdConsensusRun::scripted(user_count, 7_002).expect("supported crowd scale");

        assert_eq!(first.users, second.users);
        assert_eq!(first.event_trace(), second.event_trace());
        assert_ne!(first.event_trace(), varied.event_trace());
        assert_ne!(
            first.event_trace(),
            strict.event_trace(),
            "dynamic crowd run should not collapse into the strict Helm readiness script"
        );
        assert_eq!(first.users.len(), user_count);

        let opinion_events: Vec<_> = first
            .events
            .iter()
            .filter(|event| event.kind == CoordinationEventKind::OpinionGathered)
            .collect();
        assert_eq!(opinion_events.len(), user_count);

        let speeds: BTreeSet<_> = first
            .users
            .iter()
            .map(|user| user.contribution_speed_ms)
            .collect();
        assert!(
            speeds.len() > 1,
            "crowd run should include different contribution speeds"
        );
        assert!(first.fastest_speed_ms() < first.slowest_speed_ms());

        let opinions: BTreeSet<_> = first
            .users
            .iter()
            .map(|user| user.opinion.as_str().to_string())
            .collect();
        assert!(
            opinions.len() > 1,
            "crowd run should gather different opinions before measuring consensus"
        );

        let contribution_speeds: Vec<_> = opinion_events
            .iter()
            .map(|event| {
                event
                    .payload
                    .get("contribution_speed_ms")
                    .and_then(Value::as_u64)
                    .expect("opinion event records contribution speed")
            })
            .collect();
        let mut sorted_speeds = contribution_speeds.clone();
        sorted_speeds.sort();
        assert_eq!(
            contribution_speeds, sorted_speeds,
            "opinion events should replay in contribution-speed order"
        );

        assert!(
            first
                .events
                .iter()
                .any(|event| event.kind == CoordinationEventKind::ConsensusMeasured)
        );
        assert!(
            first
                .events
                .iter()
                .any(|event| event.kind == CoordinationEventKind::ConclusionDrafted)
        );
        let decision_event = first
            .events
            .iter()
            .find(|event| event.kind == CoordinationEventKind::DecisionRecorded)
            .expect("crowd run records a decision");
        assert_eq!(
            decision_event
                .payload
                .get("authorizes_domain_action")
                .and_then(Value::as_bool),
            Some(false)
        );
        assert!(!first.summary.conclusion.is_empty());
        assert!(!first.summary.decision.is_empty());
        assert_eq!(
            first.summary.support_count + first.summary.dissent_count,
            user_count
        );
    }
}
