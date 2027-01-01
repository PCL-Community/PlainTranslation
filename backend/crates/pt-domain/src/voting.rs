use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateTally {
    pub suggestion_id: Uuid,
    pub votes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoteDecision {
    AutoFinalize {
        suggestion_id: Uuid,
        votes: i64,
        participants: i64,
    },
    ManualReview(ManualReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManualReason {
    NoVotes,
    Tie,
    BelowMinVotes,
    BelowMinParticipants,
}

impl ManualReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            ManualReason::NoVotes => "no_votes",
            ManualReason::Tie => "tie",
            ManualReason::BelowMinVotes => "below_min_votes",
            ManualReason::BelowMinParticipants => "below_min_participants",
        }
    }
}

pub fn decide_vote(
    candidates: &[CandidateTally],
    participants: i64,
    min_votes: i64,
    min_participants: i64,
) -> VoteDecision {
    let max_votes = candidates.iter().map(|c| c.votes).max().unwrap_or(0);
    if max_votes <= 0 {
        return VoteDecision::ManualReview(ManualReason::NoVotes);
    }
    let leaders: Vec<&CandidateTally> = candidates
        .iter()
        .filter(|c| c.votes == max_votes)
        .collect();
    if leaders.len() != 1 {
        return VoteDecision::ManualReview(ManualReason::Tie);
    }
    if max_votes < min_votes {
        return VoteDecision::ManualReview(ManualReason::BelowMinVotes);
    }
    if participants < min_participants {
        return VoteDecision::ManualReview(ManualReason::BelowMinParticipants);
    }
    VoteDecision::AutoFinalize {
        suggestion_id: leaders[0].suggestion_id,
        votes: max_votes,
        participants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn picks_unique_qualified_winner() {
        let candidates = vec![
            CandidateTally { suggestion_id: id(1), votes: 4 },
            CandidateTally { suggestion_id: id(2), votes: 2 },
        ];
        assert_eq!(
            decide_vote(&candidates, 5, 3, 4),
            VoteDecision::AutoFinalize {
                suggestion_id: id(1),
                votes: 4,
                participants: 5
            }
        );
    }

    #[test]
    fn ties_and_thresholds_go_to_manual() {
        let tied = vec![
            CandidateTally { suggestion_id: id(1), votes: 3 },
            CandidateTally { suggestion_id: id(2), votes: 3 },
        ];
        assert_eq!(decide_vote(&tied, 6, 2, 2), VoteDecision::ManualReview(ManualReason::Tie));

        let low = vec![CandidateTally { suggestion_id: id(1), votes: 2 }];
        assert_eq!(
            decide_vote(&low, 5, 3, 2),
            VoteDecision::ManualReview(ManualReason::BelowMinVotes)
        );
        assert_eq!(
            decide_vote(&low, 1, 2, 2),
            VoteDecision::ManualReview(ManualReason::BelowMinParticipants)
        );
        assert_eq!(
            decide_vote(&[], 0, 2, 2),
            VoteDecision::ManualReview(ManualReason::NoVotes)
        );
    }
}
