//! Deterministic multi-user consensus use case.
//!
//! This proves Arena can start the same static coordination script at 5, 30,
//! and 100 users while preserving contribution speeds, opinion diversity, and
//! deterministic consensus decisions.

use std::collections::BTreeSet;

use arena_multi_user_consensus::{
    CONSENSUS_THRESHOLD_BPS, ConsensusEventKind, ConsensusLevel, ConsensusUseCase,
    ContributionSpeed, Decision, Opinion, STANDARD_USER_COUNTS, STATIC_USER_COUNT,
    STATIC_USERS_100,
};

#[test]
fn static_user_script_exposes_one_hundred_predictable_users() {
    assert_eq!(STATIC_USERS_100.len(), STATIC_USER_COUNT);
    assert_eq!(STATIC_USERS_100[0].id, "user-001");
    assert_eq!(STATIC_USERS_100[99].id, "user-100");

    let ids: BTreeSet<_> = STATIC_USERS_100.iter().map(|user| user.id).collect();
    assert_eq!(ids.len(), STATIC_USER_COUNT);

    let speeds: BTreeSet<_> = STATIC_USERS_100.iter().map(|user| user.speed).collect();
    assert_eq!(
        speeds,
        BTreeSet::from([
            ContributionSpeed::Fast,
            ContributionSpeed::Steady,
            ContributionSpeed::Slow,
            ContributionSpeed::Delayed,
        ])
    );

    let opinions: BTreeSet<_> = STATIC_USERS_100.iter().map(|user| user.opinion).collect();
    assert_eq!(
        opinions,
        BTreeSet::from([
            Opinion::Proceed,
            Opinion::ProceedWithGuardrails,
            Opinion::Defer,
            Opinion::Block,
        ])
    );
}

#[test]
fn consensus_usecase_starts_at_five_thirty_and_one_hundred_users() {
    let starters = [
        (5, ConsensusUseCase::five_users()),
        (30, ConsensusUseCase::thirty_users()),
        (100, ConsensusUseCase::hundred_users()),
    ];

    for (expected_count, usecase) in starters {
        let first = usecase.run();
        let second = ConsensusUseCase::with_user_count(expected_count)
            .expect("standard count is supported")
            .run();

        assert_eq!(first.event_trace(), second.event_trace());
        assert_eq!(first.user_count, expected_count);
        assert_eq!(first.users.len(), expected_count);
        assert_eq!(first.contributions.len(), expected_count);
        assert_eq!(
            first.events.len(),
            expected_count + 5,
            "one event per contribution plus the session/mix/consensus/conclusion/decision events"
        );
    }
}

#[test]
fn standard_runs_preserve_parallel_speeds_opinions_and_consensus() {
    for user_count in STANDARD_USER_COUNTS {
        let run = ConsensusUseCase::with_user_count(user_count)
            .expect("standard count is supported")
            .run();

        assert_eq!(
            run.events.first().map(|event| event.kind),
            Some(ConsensusEventKind::SessionStarted)
        );
        assert_eq!(
            run.events.last().map(|event| event.kind),
            Some(ConsensusEventKind::DecisionRecorded)
        );
        assert!(
            run.events
                .iter()
                .skip(1)
                .take(user_count)
                .all(|event| event.kind == ConsensusEventKind::ContributionAccepted)
        );

        let mut sorted = run.contributions.clone();
        sorted.sort_by(|left, right| {
            left.arrival_tick
                .cmp(&right.arrival_tick)
                .then_with(|| left.participant_id.cmp(right.participant_id))
        });
        assert_eq!(run.contributions, sorted);
        assert!(
            run.arrival_batches
                .iter()
                .any(|batch| batch.contribution_count > 1),
            "fixture should include parallel arrivals in the same deterministic batch"
        );
        assert!(
            run.speed_set().len() >= 3,
            "standard runs should preserve different contribution speeds"
        );
        assert!(
            run.opinion_set().len() >= 3,
            "standard runs should gather different opinions"
        );
        assert!(run.contributions.iter().all(|contribution| {
            contribution.signed
                && contribution.suggestion_only
                && contribution.provenance
                    == format!("static-roster://{}", contribution.participant_id)
        }));

        assert!(matches!(
            run.conclusion.level,
            ConsensusLevel::Working | ConsensusLevel::Strong
        ));
        assert!(matches!(
            run.conclusion.decision,
            Decision::ProceedWithGuardrails
        ));
        assert!(run.conclusion.consensus_basis_points >= CONSENSUS_THRESHOLD_BPS);
        assert!(!run.conclusion.statement.is_empty());
        assert!(
            run.conclusion
                .next_actions
                .contains(&"publish consensus checkpoint")
        );
        assert!(
            run.conclusion
                .next_actions
                .contains(&"admit final decision only through Converge")
        );
    }
}
