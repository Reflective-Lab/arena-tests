//! Deterministic multi-user consensus fixture for Arena tests.
//!
//! The use case models a large coordination room where users contribute at
//! different speeds, offer different opinions, and converge to a decision.
//! It is intentionally dependency-free and static so tests can replay 5, 30,
//! and 100 user sessions without wall-clock timing or generated identities.

use std::collections::{BTreeMap, BTreeSet};

pub const STATIC_USER_COUNT: usize = 100;
pub const STANDARD_USER_COUNTS: [usize; 3] = [5, 30, 100];
pub const CONSENSUS_THRESHOLD_BPS: u16 = 6_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContributionSpeed {
    Fast,
    Steady,
    Slow,
    Delayed,
}

impl ContributionSpeed {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            ContributionSpeed::Fast => "fast",
            ContributionSpeed::Steady => "steady",
            ContributionSpeed::Slow => "slow",
            ContributionSpeed::Delayed => "delayed",
        }
    }

    const fn base_tick(self) -> u64 {
        match self {
            ContributionSpeed::Fast => 0,
            ContributionSpeed::Steady => 4,
            ContributionSpeed::Slow => 8,
            ContributionSpeed::Delayed => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Opinion {
    Proceed,
    ProceedWithGuardrails,
    Defer,
    Block,
}

impl Opinion {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Opinion::Proceed => "proceed",
            Opinion::ProceedWithGuardrails => "proceed-with-guardrails",
            Opinion::Defer => "defer",
            Opinion::Block => "block",
        }
    }

    const fn supports_decision(self) -> bool {
        matches!(self, Opinion::Proceed | Opinion::ProceedWithGuardrails)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaticUser {
    pub id: &'static str,
    pub display_name: &'static str,
    pub role: &'static str,
    pub speed: ContributionSpeed,
    pub opinion: Opinion,
    pub rationale: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub sequence: u64,
    pub arrival_tick: u64,
    pub arrival_batch: u64,
    pub ordering_key: String,
    pub participant_id: &'static str,
    pub participant_role: &'static str,
    pub speed: ContributionSpeed,
    pub opinion: Opinion,
    pub signed: bool,
    pub suggestion_only: bool,
    pub provenance: String,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsensusLevel {
    Strong,
    Working,
    NoConsensus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    ProceedWithGuardrails,
    ReopenForMoreInput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsensusConclusion {
    pub decision: Decision,
    pub level: ConsensusLevel,
    pub support_count: usize,
    pub concern_count: usize,
    pub block_count: usize,
    pub consensus_basis_points: u16,
    pub statement: String,
    pub next_actions: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsensusEventKind {
    SessionStarted,
    ContributionAccepted,
    OpinionsMixed,
    ConsensusCalculated,
    ConclusionDrafted,
    DecisionRecorded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsensusEvent {
    pub sequence: u64,
    pub kind: ConsensusEventKind,
    pub payload: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrivalBatch {
    pub arrival_tick: u64,
    pub contribution_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsensusRun {
    pub user_count: usize,
    pub users: Vec<StaticUser>,
    pub contributions: Vec<Contribution>,
    pub arrival_batches: Vec<ArrivalBatch>,
    pub opinion_counts: BTreeMap<Opinion, usize>,
    pub conclusion: ConsensusConclusion,
    pub events: Vec<ConsensusEvent>,
}

impl ConsensusRun {
    #[must_use]
    pub fn event_trace(&self) -> Vec<(u64, ConsensusEventKind, String)> {
        self.events
            .iter()
            .map(|event| (event.sequence, event.kind, event.payload.clone()))
            .collect()
    }

    #[must_use]
    pub fn speed_set(&self) -> BTreeSet<ContributionSpeed> {
        self.contributions
            .iter()
            .map(|contribution| contribution.speed)
            .collect()
    }

    #[must_use]
    pub fn opinion_set(&self) -> BTreeSet<Opinion> {
        self.contributions
            .iter()
            .map(|contribution| contribution.opinion)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsensusUseCase {
    user_count: usize,
}

impl ConsensusUseCase {
    pub fn with_user_count(user_count: usize) -> Result<Self, String> {
        if !(1..=STATIC_USER_COUNT).contains(&user_count) {
            return Err(format!(
                "user_count must be between 1 and {STATIC_USER_COUNT}; got {user_count}"
            ));
        }
        Ok(Self { user_count })
    }

    #[must_use]
    pub fn five_users() -> Self {
        Self::with_user_count(5).expect("5 users is a supported consensus scale")
    }

    #[must_use]
    pub fn thirty_users() -> Self {
        Self::with_user_count(30).expect("30 users is a supported consensus scale")
    }

    #[must_use]
    pub fn hundred_users() -> Self {
        Self::with_user_count(100).expect("100 users is a supported consensus scale")
    }

    #[must_use]
    pub fn run(self) -> ConsensusRun {
        let users = STATIC_USERS_100[..self.user_count].to_vec();
        let contributions = contributions_for(&users);
        let arrival_batches = arrival_batches_for(&contributions);
        let opinion_counts = opinion_counts_for(&contributions);
        let conclusion = conclusion_for(self.user_count, &opinion_counts);
        let events = events_for(
            self.user_count,
            &contributions,
            &opinion_counts,
            &conclusion,
        );

        ConsensusRun {
            user_count: self.user_count,
            users,
            contributions,
            arrival_batches,
            opinion_counts,
            conclusion,
            events,
        }
    }
}

#[derive(Clone)]
struct ScheduledContribution {
    arrival_tick: u64,
    ordering_key: String,
    user: StaticUser,
}

fn contributions_for(users: &[StaticUser]) -> Vec<Contribution> {
    let mut scheduled: Vec<_> = users
        .iter()
        .copied()
        .enumerate()
        .map(|(index, user)| {
            let arrival_tick = user.speed.base_tick() + (index as u64 % 3);
            ScheduledContribution {
                arrival_tick,
                ordering_key: format!("{arrival_tick:03}:{}", user.id),
                user,
            }
        })
        .collect();

    scheduled.sort_by(|left, right| {
        left.arrival_tick
            .cmp(&right.arrival_tick)
            .then_with(|| left.user.id.cmp(right.user.id))
    });

    scheduled
        .into_iter()
        .enumerate()
        .map(|(index, scheduled)| Contribution {
            sequence: index as u64 + 1,
            arrival_tick: scheduled.arrival_tick,
            arrival_batch: scheduled.arrival_tick,
            ordering_key: scheduled.ordering_key,
            participant_id: scheduled.user.id,
            participant_role: scheduled.user.role,
            speed: scheduled.user.speed,
            opinion: scheduled.user.opinion,
            signed: true,
            suggestion_only: true,
            provenance: format!("static-roster://{}", scheduled.user.id),
            body: format!(
                "{} contributes {}: {}",
                scheduled.user.display_name,
                scheduled.user.opinion.as_str(),
                scheduled.user.rationale
            ),
        })
        .collect()
}

fn arrival_batches_for(contributions: &[Contribution]) -> Vec<ArrivalBatch> {
    let mut counts = BTreeMap::<u64, usize>::new();
    for contribution in contributions {
        *counts.entry(contribution.arrival_batch).or_default() += 1;
    }
    counts
        .into_iter()
        .map(|(arrival_tick, contribution_count)| ArrivalBatch {
            arrival_tick,
            contribution_count,
        })
        .collect()
}

fn opinion_counts_for(contributions: &[Contribution]) -> BTreeMap<Opinion, usize> {
    let mut counts = BTreeMap::new();
    for contribution in contributions {
        *counts.entry(contribution.opinion).or_default() += 1;
    }
    counts
}

fn conclusion_for(
    user_count: usize,
    opinion_counts: &BTreeMap<Opinion, usize>,
) -> ConsensusConclusion {
    let support_count = opinion_counts
        .iter()
        .filter_map(|(opinion, count)| opinion.supports_decision().then_some(*count))
        .sum::<usize>();
    let concern_count = opinion_counts.get(&Opinion::Defer).copied().unwrap_or(0);
    let block_count = opinion_counts.get(&Opinion::Block).copied().unwrap_or(0);
    let consensus_basis_points = ((support_count * 10_000) / user_count) as u16;
    let level = if consensus_basis_points >= 7_500 {
        ConsensusLevel::Strong
    } else if consensus_basis_points >= CONSENSUS_THRESHOLD_BPS {
        ConsensusLevel::Working
    } else {
        ConsensusLevel::NoConsensus
    };
    let decision = if matches!(level, ConsensusLevel::Strong | ConsensusLevel::Working) {
        Decision::ProceedWithGuardrails
    } else {
        Decision::ReopenForMoreInput
    };

    ConsensusConclusion {
        decision,
        level,
        support_count,
        concern_count,
        block_count,
        consensus_basis_points,
        statement: format!(
            "{support_count}/{user_count} users support proceeding; concerns remain from {concern_count} defer and {block_count} block opinions."
        ),
        next_actions: match decision {
            Decision::ProceedWithGuardrails => vec![
                "publish consensus checkpoint",
                "carry blockers as explicit gate follow-up",
                "admit final decision only through Converge",
            ],
            Decision::ReopenForMoreInput => vec![
                "open another contribution round",
                "assign probes to unresolved objections",
            ],
        },
    }
}

fn events_for(
    user_count: usize,
    contributions: &[Contribution],
    opinion_counts: &BTreeMap<Opinion, usize>,
    conclusion: &ConsensusConclusion,
) -> Vec<ConsensusEvent> {
    let mut events = Vec::with_capacity(contributions.len() + 5);
    push_event(
        &mut events,
        ConsensusEventKind::SessionStarted,
        format!("users={user_count};topic=multi-user-consensus"),
    );
    for contribution in contributions {
        push_event(
            &mut events,
            ConsensusEventKind::ContributionAccepted,
            format!(
                "participant={};tick={};speed={};opinion={};suggestion_only={}",
                contribution.participant_id,
                contribution.arrival_tick,
                contribution.speed.as_str(),
                contribution.opinion.as_str(),
                contribution.suggestion_only
            ),
        );
    }
    push_event(
        &mut events,
        ConsensusEventKind::OpinionsMixed,
        format!(
            "proceed={};guardrails={};defer={};block={}",
            opinion_counts.get(&Opinion::Proceed).copied().unwrap_or(0),
            opinion_counts
                .get(&Opinion::ProceedWithGuardrails)
                .copied()
                .unwrap_or(0),
            opinion_counts.get(&Opinion::Defer).copied().unwrap_or(0),
            opinion_counts.get(&Opinion::Block).copied().unwrap_or(0)
        ),
    );
    push_event(
        &mut events,
        ConsensusEventKind::ConsensusCalculated,
        format!(
            "support={};bps={};level={:?}",
            conclusion.support_count, conclusion.consensus_basis_points, conclusion.level
        ),
    );
    push_event(
        &mut events,
        ConsensusEventKind::ConclusionDrafted,
        conclusion.statement.clone(),
    );
    push_event(
        &mut events,
        ConsensusEventKind::DecisionRecorded,
        format!("decision={:?}", conclusion.decision),
    );
    events
}

fn push_event(events: &mut Vec<ConsensusEvent>, kind: ConsensusEventKind, payload: String) {
    events.push(ConsensusEvent {
        sequence: events.len() as u64 + 1,
        kind,
        payload,
    });
}

macro_rules! user {
    ($num:literal, $role:literal, $speed:ident, $opinion:ident, $rationale:literal) => {
        StaticUser {
            id: concat!("user-", $num),
            display_name: concat!("Static User ", $num),
            role: $role,
            speed: ContributionSpeed::$speed,
            opinion: Opinion::$opinion,
            rationale: $rationale,
        }
    };
}

pub const STATIC_USERS_100: [StaticUser; STATIC_USER_COUNT] = [
    user!(
        "001",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "002",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("003", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "004",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "005",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "006",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "007",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("008", "legal", Delayed, Defer, "needs sign-off language"),
    user!("009", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "010",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "011",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "012",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("013", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "014",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "015",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "016",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "017",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("018", "legal", Delayed, Defer, "needs sign-off language"),
    user!("019", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "020",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "021",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "022",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("023", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "024",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "025",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "026",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "027",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("028", "legal", Delayed, Defer, "needs sign-off language"),
    user!("029", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "030",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "031",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "032",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("033", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "034",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "035",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "036",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "037",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("038", "legal", Delayed, Defer, "needs sign-off language"),
    user!("039", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "040",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "041",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "042",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("043", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "044",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "045",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "046",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "047",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("048", "legal", Delayed, Defer, "needs sign-off language"),
    user!("049", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "050",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "051",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "052",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("053", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "054",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "055",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "056",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "057",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("058", "legal", Delayed, Defer, "needs sign-off language"),
    user!("059", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "060",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "061",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "062",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("063", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "064",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "065",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "066",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "067",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("068", "legal", Delayed, Defer, "needs sign-off language"),
    user!("069", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "070",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "071",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "072",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("073", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "074",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "075",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "076",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "077",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("078", "legal", Delayed, Defer, "needs sign-off language"),
    user!("079", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "080",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "081",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "082",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("083", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "084",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "085",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "086",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "087",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("088", "legal", Delayed, Defer, "needs sign-off language"),
    user!("089", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "090",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
    user!(
        "091",
        "strategy",
        Fast,
        ProceedWithGuardrails,
        "support with explicit checkpoints"
    ),
    user!(
        "092",
        "operations",
        Steady,
        Proceed,
        "capacity is available"
    ),
    user!("093", "risk", Slow, Defer, "needs rollback detail"),
    user!(
        "094",
        "customer",
        Fast,
        ProceedWithGuardrails,
        "customer communications need an owner"
    ),
    user!(
        "095",
        "security",
        Delayed,
        Block,
        "block until access review is complete"
    ),
    user!(
        "096",
        "finance",
        Steady,
        Proceed,
        "budget impact is acceptable"
    ),
    user!(
        "097",
        "support",
        Slow,
        ProceedWithGuardrails,
        "support playbook is required"
    ),
    user!("098", "legal", Delayed, Defer, "needs sign-off language"),
    user!("099", "product", Fast, Proceed, "unblocks roadmap decision"),
    user!(
        "100",
        "engineering",
        Steady,
        ProceedWithGuardrails,
        "requires rollout guardrails"
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_script_has_one_hundred_predictable_users() {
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
    fn standard_runs_are_deterministic() {
        for user_count in STANDARD_USER_COUNTS {
            let first = ConsensusUseCase::with_user_count(user_count)
                .expect("standard count is supported")
                .run();
            let second = ConsensusUseCase::with_user_count(user_count)
                .expect("standard count is supported")
                .run();

            assert_eq!(first, second);
            assert_eq!(first.user_count, user_count);
            assert_eq!(first.contributions.len(), user_count);
            assert!(matches!(
                first.conclusion.decision,
                Decision::ProceedWithGuardrails
            ));
        }
    }

    #[test]
    fn standard_runs_preserve_parallelism_and_consensus() {
        for user_count in STANDARD_USER_COUNTS {
            let run = ConsensusUseCase::with_user_count(user_count)
                .expect("standard count is supported")
                .run();

            assert!(
                run.arrival_batches
                    .iter()
                    .any(|batch| batch.contribution_count > 1),
                "fixture should include deterministic same-tick arrivals"
            );
            assert!(run.speed_set().len() >= 3);
            assert!(run.opinion_set().len() >= 3);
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
            assert!(run.conclusion.consensus_basis_points >= CONSENSUS_THRESHOLD_BPS);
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
}
