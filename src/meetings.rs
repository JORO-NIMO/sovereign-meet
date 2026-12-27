//! PostgreSQL meeting, participant, and recording-consent domain logic.
//! Every operation derives principal identity from an authenticated session
//! and enforces tenant isolation, role checks, and roster-bound consent.
use crate::identity::{Identity, IdentityError};
use serde::Serialize;
use sqlx::{types::Uuid, Postgres, Transaction};
use std::sync::Arc;

type Result<T> = std::result::Result<T, IdentityError>;
type Tx = Transaction<'static, Postgres>;

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ConsentStatus {
    pub meeting_id: String,
    pub ballot_id: Option<String>,
    pub roster_revision: i64,
    pub eligible_voters: i64,
    pub approved_voters: i64,
    pub unanimous: bool,
    pub recording_enabled: bool,
}

pub struct Meetings {
    identity: Arc<Identity>,
}

impl Meetings {
    pub fn new(identity: Arc<Identity>) -> Self {
        Self { identity }
    }

    async fn scoped(&self, org: Uuid) -> Result<(Tx, bool)> {
        let mut tx = self.identity.pool().begin().await?;
        sqlx::query("SELECT set_config('meet.org_id',$1,true)")
            .bind(org.to_string())
            .execute(&mut *tx)
            .await?;
        let recording_enabled: bool = sqlx::query_scalar(
            "SELECT recording_enabled FROM meet.organizations
            WHERE org_id=$1 AND disabled_at IS NULL FOR SHARE",
        )
        .bind(org)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        Ok((tx, recording_enabled))
    }

    async fn event(tx: &mut Tx, org: Uuid, actor: Uuid, subject: Uuid, event: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO meet.audit_events(org_id,actor_id,subject_id,event_type)
            VALUES ($1,$2,$3,$4)",
        )
        .bind(org)
        .bind(actor)
        .bind(subject)
        .bind(event)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    async fn close_open_ballots(tx: &mut Tx, org: Uuid, meeting_id: Uuid) -> Result<()> {
        sqlx::query(
            "UPDATE meet.ballots SET closed_at=clock_timestamp()
            WHERE org_id=$1 AND meeting_id=$2 AND closed_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .execute(&mut **tx)
        .await?;
        // Stop any pending or active recording whenever consent is invalidated or revoked.
        sqlx::query(
            "UPDATE meet.recordings SET state='stopped'
            WHERE org_id=$1 AND meeting_id=$2 AND state IN ('pending','active')",
        )
        .bind(org)
        .bind(meeting_id)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    pub async fn create_meeting(&self, org: Uuid, actor_token: &str) -> Result<Uuid> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        let meeting_id: Uuid = sqlx::query_scalar(
            "INSERT INTO meet.meetings(org_id,host_id) VALUES ($1,$2) RETURNING meeting_id",
        )
        .bind(org)
        .bind(actor.user_id)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO meet.participants(org_id,meeting_id,user_id,moderator,admitted_at)
            VALUES ($1,$2,$3,true,now())",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await?;
        Self::event(&mut tx, org, actor.user_id, meeting_id, "meeting.created").await?;
        tx.commit().await?;
        Ok(meeting_id)
    }

    pub async fn join_meeting(&self, org: Uuid, actor_token: &str, meeting_id: Uuid) -> Result<()> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        sqlx::query_scalar::<_, Uuid>(
            "SELECT meeting_id FROM meet.meetings
            WHERE org_id=$1 AND meeting_id=$2 AND ended_at IS NULL FOR SHARE",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        sqlx::query(
            "INSERT INTO meet.participants(org_id,meeting_id,user_id)
            VALUES ($1,$2,$3) ON CONFLICT DO NOTHING",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await?;
        Self::event(
            &mut tx,
            org,
            actor.user_id,
            meeting_id,
            "meeting.join_requested",
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn admit_participant(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
        target_user_id: Uuid,
    ) -> Result<i64> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        let host_id: Uuid = sqlx::query_scalar(
            "SELECT host_id FROM meet.meetings
            WHERE org_id=$1 AND meeting_id=$2 AND ended_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let is_moderator: bool = if actor.user_id == host_id {
            true
        } else {
            sqlx::query_scalar(
                "SELECT moderator FROM meet.participants
                WHERE org_id=$1 AND meeting_id=$2 AND user_id=$3
                AND admitted_at IS NOT NULL AND left_at IS NULL",
            )
            .bind(org)
            .bind(meeting_id)
            .bind(actor.user_id)
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or(false)
        };
        if !is_moderator {
            return Err(IdentityError::Denied);
        }
        let updated = sqlx::query(
            "UPDATE meet.participants SET admitted_at=clock_timestamp()
            WHERE org_id=$1 AND meeting_id=$2 AND user_id=$3
            AND admitted_at IS NULL AND left_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(target_user_id)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(IdentityError::Denied);
        }
        let rev: i64 = sqlx::query_scalar(
            "UPDATE meet.meetings SET roster_revision=roster_revision+1
            WHERE org_id=$1 AND meeting_id=$2 RETURNING roster_revision",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_one(&mut *tx)
        .await?;
        // Roster change invalidates any open recording consent ballot.
        Self::close_open_ballots(&mut tx, org, meeting_id).await?;
        Self::event(
            &mut tx,
            org,
            actor.user_id,
            target_user_id,
            "meeting.participant_admitted",
        )
        .await?;
        tx.commit().await?;
        Ok(rev)
    }

    pub async fn leave_meeting(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
    ) -> Result<i64> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        sqlx::query_scalar::<_, Uuid>(
            "SELECT meeting_id FROM meet.meetings
            WHERE org_id=$1 AND meeting_id=$2 AND ended_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let updated = sqlx::query(
            "UPDATE meet.participants SET left_at=clock_timestamp()
            WHERE org_id=$1 AND meeting_id=$2 AND user_id=$3
            AND admitted_at IS NOT NULL AND left_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(IdentityError::Denied);
        }
        let rev: i64 = sqlx::query_scalar(
            "UPDATE meet.meetings SET roster_revision=roster_revision+1
            WHERE org_id=$1 AND meeting_id=$2 RETURNING roster_revision",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_one(&mut *tx)
        .await?;
        Self::close_open_ballots(&mut tx, org, meeting_id).await?;
        Self::event(
            &mut tx,
            org,
            actor.user_id,
            meeting_id,
            "meeting.participant_left",
        )
        .await?;
        tx.commit().await?;
        Ok(rev)
    }

    pub async fn request_consent_ballot(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
    ) -> Result<Uuid> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, recording_enabled) = self.scoped(org).await?;
        if !recording_enabled {
            return Err(IdentityError::Denied);
        }
        let (host_id, roster_revision): (Uuid, i64) = sqlx::query_as(
            "SELECT host_id, roster_revision FROM meet.meetings
            WHERE org_id=$1 AND meeting_id=$2 AND ended_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        if actor.user_id != host_id {
            return Err(IdentityError::Denied);
        }
        Self::close_open_ballots(&mut tx, org, meeting_id).await?;
        let ballot_id: Uuid = sqlx::query_scalar(
            "INSERT INTO meet.ballots(org_id,meeting_id,roster_revision)
            VALUES ($1,$2,$3) RETURNING ballot_id",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(roster_revision)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query(
            "INSERT INTO meet.ballot_voters(org_id,meeting_id,ballot_id,user_id)
            SELECT org_id,meeting_id,$3,user_id FROM meet.participants
            WHERE org_id=$1 AND meeting_id=$2 AND admitted_at IS NOT NULL AND left_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .execute(&mut *tx)
        .await?;
        Self::event(
            &mut tx,
            org,
            actor.user_id,
            ballot_id,
            "consent.ballot_opened",
        )
        .await?;
        tx.commit().await?;
        Ok(ballot_id)
    }

    pub async fn vote_consent(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
        ballot_id: Uuid,
        approved: bool,
    ) -> Result<()> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        sqlx::query_scalar::<_, Uuid>(
            "SELECT ballot_id FROM meet.ballots
            WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3 AND closed_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        // Enforce ballot eligibility explicitly before inserting decision.
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM meet.ballot_voters
            WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3 AND user_id=$4",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .bind(actor.user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let inserted = sqlx::query(
            "INSERT INTO meet.consent_decisions(org_id,meeting_id,ballot_id,user_id,approved)
            VALUES ($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .bind(actor.user_id)
        .bind(approved)
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() != 1 {
            return Err(IdentityError::Denied);
        }
        if !approved {
            Self::close_open_ballots(&mut tx, org, meeting_id).await?;
        }
        Self::event(&mut tx, org, actor.user_id, ballot_id, "consent.voted").await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn revoke_consent(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
        ballot_id: Uuid,
    ) -> Result<()> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        sqlx::query_scalar::<_, Uuid>(
            "SELECT ballot_id FROM meet.ballots
            WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3 AND closed_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let updated = sqlx::query(
            "UPDATE meet.consent_decisions SET revoked_at=clock_timestamp()
            WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3 AND user_id=$4
            AND approved=true AND revoked_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .bind(actor.user_id)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(IdentityError::Denied);
        }
        Self::close_open_ballots(&mut tx, org, meeting_id).await?;
        Self::event(&mut tx, org, actor.user_id, ballot_id, "consent.revoked").await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn consent_status(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
    ) -> Result<ConsentStatus> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, recording_enabled) = self.scoped(org).await?;
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM meet.participants
            WHERE org_id=$1 AND meeting_id=$2 AND user_id=$3
            AND admitted_at IS NOT NULL AND left_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(actor.user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let roster_revision: i64 = sqlx::query_scalar(
            "SELECT roster_revision FROM meet.meetings WHERE org_id=$1 AND meeting_id=$2",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_one(&mut *tx)
        .await?;
        let open_ballot: Option<Uuid> = sqlx::query_scalar(
            "SELECT ballot_id FROM meet.ballots
            WHERE org_id=$1 AND meeting_id=$2 AND closed_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_optional(&mut *tx)
        .await?;
        let (eligible_voters, approved_voters) = if let Some(bid) = open_ballot {
            let eligible: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM meet.ballot_voters
                WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3",
            )
            .bind(org)
            .bind(meeting_id)
            .bind(bid)
            .fetch_one(&mut *tx)
            .await?;
            let approved: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM meet.consent_decisions
                WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3
                AND approved=true AND revoked_at IS NULL",
            )
            .bind(org)
            .bind(meeting_id)
            .bind(bid)
            .fetch_one(&mut *tx)
            .await?;
            (eligible, approved)
        } else {
            (0, 0)
        };
        tx.commit().await?;
        let unanimous = recording_enabled
            && open_ballot.is_some()
            && eligible_voters > 0
            && eligible_voters == approved_voters;
        Ok(ConsentStatus {
            meeting_id: meeting_id.to_string(),
            ballot_id: open_ballot.map(|id| id.to_string()),
            roster_revision,
            eligible_voters,
            approved_voters,
            unanimous,
            recording_enabled,
        })
    }

    /// Verify that the authenticated principal is an admitted, active participant
    /// of an active meeting. Returns `(user_id, is_moderator_or_host)`.
    pub async fn is_admitted(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
    ) -> Result<(Uuid, bool)> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        let host_id: Uuid = sqlx::query_scalar(
            "SELECT host_id FROM meet.meetings
            WHERE org_id=$1 AND meeting_id=$2 AND ended_at IS NULL FOR SHARE",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let moderator: bool = sqlx::query_scalar(
            "SELECT moderator FROM meet.participants
            WHERE org_id=$1 AND meeting_id=$2 AND user_id=$3
            AND admitted_at IS NOT NULL AND left_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(actor.user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        tx.commit().await?;
        Ok((actor.user_id, moderator || actor.user_id == host_id))
    }

    /// Start a server-side recording only when the organization enables recording,
    /// the caller is the meeting host, the ballot is open for the current roster
    /// revision, and 100% of eligible voters have unrevoked approvals.
    pub async fn start_recording(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
        ballot_id: Uuid,
        retain_days: i32,
    ) -> Result<Uuid> {
        if !(1..=365).contains(&retain_days) {
            return Err(IdentityError::InvalidInput);
        }
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, recording_enabled) = self.scoped(org).await?;
        if !recording_enabled {
            return Err(IdentityError::Denied);
        }
        let (host_id, roster_revision): (Uuid, i64) = sqlx::query_as(
            "SELECT host_id, roster_revision FROM meet.meetings
            WHERE org_id=$1 AND meeting_id=$2 AND ended_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(meeting_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        if actor.user_id != host_id {
            return Err(IdentityError::Denied);
        }
        let ballot_rev: i64 = sqlx::query_scalar(
            "SELECT roster_revision FROM meet.ballots
            WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3 AND closed_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        if ballot_rev != roster_revision {
            return Err(IdentityError::Denied);
        }
        let eligible: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM meet.ballot_voters
            WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .fetch_one(&mut *tx)
        .await?;
        let approved: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM meet.consent_decisions
            WHERE org_id=$1 AND meeting_id=$2 AND ballot_id=$3
            AND approved=true AND revoked_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .fetch_one(&mut *tx)
        .await?;
        if eligible == 0 || approved != eligible {
            return Err(IdentityError::Denied);
        }
        let recording_id: Uuid = sqlx::query_scalar(
            "INSERT INTO meet.recordings(org_id,meeting_id,ballot_id,state,retain_until)
            VALUES ($1,$2,$3,'active',now() + make_interval(days => $4))
            ON CONFLICT DO NOTHING RETURNING recording_id",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(ballot_id)
        .bind(retain_days)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        Self::event(
            &mut tx,
            org,
            actor.user_id,
            recording_id,
            "recording.started",
        )
        .await?;
        tx.commit().await?;
        Ok(recording_id)
    }

    pub async fn stop_recording(
        &self,
        org: Uuid,
        actor_token: &str,
        meeting_id: Uuid,
        recording_id: Uuid,
    ) -> Result<()> {
        let actor = self.identity.resolve(org, actor_token).await?;
        let (mut tx, _) = self.scoped(org).await?;
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM meet.participants
            WHERE org_id=$1 AND meeting_id=$2 AND user_id=$3
            AND admitted_at IS NOT NULL AND left_at IS NULL",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(actor.user_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let updated = sqlx::query(
            "UPDATE meet.recordings SET state='stopped'
            WHERE org_id=$1 AND meeting_id=$2 AND recording_id=$3
            AND state IN ('pending','active')",
        )
        .bind(org)
        .bind(meeting_id)
        .bind(recording_id)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(IdentityError::Denied);
        }
        Self::event(
            &mut tx,
            org,
            actor.user_id,
            recording_id,
            "recording.stopped",
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
