//! PostgreSQL identity boundary. Only trusted policy and delivery adapters may
//! call enrollment or receive a challenge. Never serialize delivery secrets.
use crate::credentials;
use sqlx::{types::Uuid, PgPool, Postgres, Transaction};
use std::sync::Arc;
use tokio::sync::Semaphore;

#[derive(Debug, PartialEq, Eq)]
pub enum IdentityError {
    Denied,
    InvalidInput,
    Busy,
    Storage,
}

impl From<sqlx::Error> for IdentityError {
    fn from(_: sqlx::Error) -> Self {
        Self::Storage
    }
}

type Result<T> = std::result::Result<T, IdentityError>;
type Tx = Transaction<'static, Postgres>;

pub struct Principal {
    pub user_id: Uuid,
    pub administrator: bool,
}

pub struct Identity {
    pool: PgPool,
    workers: Arc<Semaphore>,
    dummy_hash: String,
}

fn secret() -> Result<String> {
    credentials::session_token().map_err(|_| IdentityError::Storage)
}

fn normalize(email: &str) -> Result<String> {
    let address = email.trim().to_lowercase();
    let (local, domain) = address.split_once('@').ok_or(IdentityError::InvalidInput)?;
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || address.len() > 254
        || address.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return Err(IdentityError::InvalidInput);
    }
    Ok(address)
}

impl Identity {
    pub async fn new(pool: PgPool) -> Result<Self> {
        let unsafe_role: bool = sqlx::query_scalar(
            "SELECT rolsuper OR rolbypassrls OR has_schema_privilege('meet','CREATE')
             FROM pg_roles WHERE rolname = current_user",
        )
        .fetch_one(&pool)
        .await?;
        if unsafe_role {
            return Err(IdentityError::Denied);
        }
        let dummy_hash = tokio::task::spawn_blocking(|| {
            credentials::hash_secret(&secret()?).map_err(|_| IdentityError::Storage)
        })
        .await
        .map_err(|_| IdentityError::Storage)??;
        Ok(Self {
            pool,
            workers: Arc::new(Semaphore::new(4)),
            dummy_hash,
        })
    }

    pub(crate) fn pool(&self) -> &PgPool {
        &self.pool
    }

    async fn work<T: Send + 'static>(&self, job: impl FnOnce() -> T + Send + 'static) -> Result<T> {
        let permit = self
            .workers
            .clone()
            .try_acquire_owned()
            .map_err(|_| IdentityError::Busy)?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            job()
        })
        .await
        .map_err(|_| IdentityError::Storage)
    }

    async fn password(&self, value: &str) -> Result<String> {
        if !credentials::password_allowed(value) {
            return Err(IdentityError::InvalidInput);
        }
        let value = value.to_owned();
        self.work(move || credentials::hash_secret(&value))
            .await?
            .map_err(|_| IdentityError::Storage)
    }

    async fn scoped(&self, org: Uuid) -> Result<Tx> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT set_config('meet.org_id',$1,true)")
            .bind(org.to_string())
            .execute(&mut *tx)
            .await?;
        sqlx::query_scalar::<_, Uuid>(
            "SELECT org_id FROM meet.organizations
            WHERE org_id=$1 AND disabled_at IS NULL FOR SHARE",
        )
        .bind(org)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        Ok(tx)
    }

    async fn event(
        tx: &mut Tx,
        org: Uuid,
        actor: Option<Uuid>,
        subject: Uuid,
        event: &str,
    ) -> Result<()> {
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

    async fn issue(tx: &mut Tx, org: Uuid, user: Uuid, purpose: &str) -> Result<String> {
        let challenge = secret()?;
        sqlx::query(
            "UPDATE meet.challenges SET consumed_at=clock_timestamp()
            WHERE org_id=$1 AND user_id=$2 AND purpose=$3 AND consumed_at IS NULL",
        )
        .bind(org)
        .bind(user)
        .bind(purpose)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO meet.challenges(org_id,user_id,purpose,token_digest,expires_at)
            VALUES ($1,$2,$3,$4,now()+interval '10 minutes')",
        )
        .bind(org)
        .bind(user)
        .bind(purpose)
        .bind(credentials::digest(&challenge).to_vec())
        .execute(&mut **tx)
        .await?;
        Ok(challenge)
    }

    /// The caller must validate an invitation or equivalent admission policy first.
    pub async fn enroll(&self, org: Uuid, email: &str, password: &str) -> Result<String> {
        let address = normalize(email)?;
        let phc = self.password(password).await?;
        let mut tx = self.scoped(org).await?;
        let user: Uuid = sqlx::query_scalar(
            "INSERT INTO meet.users(org_id,email,password_phc)
            VALUES ($1,$2,$3) ON CONFLICT DO NOTHING RETURNING user_id",
        )
        .bind(org)
        .bind(address)
        .bind(phc)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        sqlx::query("INSERT INTO meet.memberships(org_id,user_id) VALUES ($1,$2)")
            .bind(org)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        let challenge = Self::issue(&mut tx, org, user, "verify").await?;
        Self::event(&mut tx, org, None, user, "identity.enrolled").await?;
        tx.commit().await?;
        Ok(challenge)
    }

    async fn consume(tx: &mut Tx, org: Uuid, challenge: &str, purpose: &str) -> Result<Uuid> {
        let digest = credentials::digest(challenge).to_vec();
        // Lock the account before mutating challenges, using the same lock order as issuance.
        let user: Uuid = sqlx::query_scalar(
            "SELECT u.user_id FROM meet.users u
            JOIN meet.challenges c USING(org_id,user_id)
            JOIN meet.memberships m USING(org_id,user_id)
            WHERE u.org_id=$1 AND c.token_digest=$2 AND c.purpose=$3
            AND u.disabled_at IS NULL AND m.revoked_at IS NULL
            AND c.consumed_at IS NULL AND c.expires_at > clock_timestamp()
            FOR UPDATE OF u,m",
        )
        .bind(org)
        .bind(&digest)
        .bind(purpose)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let res = sqlx::query(
            "UPDATE meet.challenges SET consumed_at=clock_timestamp()
            WHERE org_id=$1 AND token_digest=$2 AND user_id=$3 AND purpose=$4
            AND attempts < 5 AND consumed_at IS NULL AND expires_at > clock_timestamp()",
        )
        .bind(org)
        .bind(digest)
        .bind(user)
        .bind(purpose)
        .execute(&mut **tx)
        .await?;
        if res.rows_affected() != 1 {
            return Err(IdentityError::Denied);
        }
        Ok(user)
    }

    pub async fn verify(&self, org: Uuid, challenge: &str) -> Result<()> {
        let mut tx = self.scoped(org).await?;
        let user = Self::consume(&mut tx, org, challenge, "verify").await?;
        sqlx::query("UPDATE meet.users SET verified_at=now() WHERE org_id=$1 AND user_id=$2")
            .bind(org)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        Self::event(&mut tx, org, Some(user), user, "identity.verified").await?;
        tx.commit().await?;
        Ok(())
    }

    /// Deliver only to the account's verified address via a trusted out-of-band channel.
    pub async fn request_reset(&self, org: Uuid, email: &str) -> Result<String> {
        let mut tx = self.scoped(org).await?;
        let user: Uuid = sqlx::query_scalar(
            "SELECT user_id FROM meet.users JOIN meet.memberships USING(org_id,user_id)
            WHERE org_id=$1 AND email=$2 AND verified_at IS NOT NULL AND disabled_at IS NULL
            AND revoked_at IS NULL FOR UPDATE",
        )
        .bind(org)
        .bind(normalize(email)?)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let token = Self::issue(&mut tx, org, user, "reset").await?;
        Self::event(&mut tx, org, None, user, "identity.reset_requested").await?;
        tx.commit().await?;
        Ok(token)
    }

    pub async fn reset(&self, org: Uuid, challenge: &str, password: &str) -> Result<()> {
        let phc = self.password(password).await?;
        let mut tx = self.scoped(org).await?;
        let user = Self::consume(&mut tx, org, challenge, "reset").await?;
        sqlx::query("UPDATE meet.users SET password_phc=$1 WHERE org_id=$2 AND user_id=$3")
            .bind(phc)
            .bind(org)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        Self::revoke_all(&mut tx, org, user).await?;
        Self::event(&mut tx, org, Some(user), user, "identity.reset").await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn login(&self, org: Uuid, email: &str, password: &str) -> Result<String> {
        if password.len() > 1024 {
            return Err(IdentityError::Denied);
        }
        let mut tx = self.scoped(org).await?;
        let candidate: Option<(Uuid, String)> = sqlx::query_as(
            "SELECT user_id,password_phc
            FROM meet.users JOIN meet.memberships USING(org_id,user_id)
            WHERE org_id=$1 AND email=$2 AND disabled_at IS NULL AND verified_at IS NOT NULL
            AND password_phc IS NOT NULL AND revoked_at IS NULL",
        )
        .bind(org)
        .bind(normalize(email)?)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        let hash = candidate
            .as_ref()
            .map(|(_, h)| h)
            .unwrap_or(&self.dummy_hash)
            .clone();
        let input = password.to_owned();
        if !self
            .work(move || credentials::verify_secret(&input, &hash))
            .await?
        {
            return Err(IdentityError::Denied);
        }
        let (user, phc) = candidate.ok_or(IdentityError::Denied)?;
        let mut tx = self.scoped(org).await?;
        // Reject concurrent password resets and membership changes after the slow hash.
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM meet.users JOIN meet.memberships USING(org_id,user_id)
            WHERE org_id=$1 AND user_id=$2 AND password_phc=$3 AND disabled_at IS NULL
            AND verified_at IS NOT NULL AND revoked_at IS NULL FOR SHARE",
        )
        .bind(org)
        .bind(user)
        .bind(phc)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let token = secret()?;
        sqlx::query(
            "INSERT INTO meet.sessions(org_id,user_id,token_digest,expires_at)
            VALUES ($1,$2,$3,now()+interval '8 hours')",
        )
        .bind(org)
        .bind(user)
        .bind(credentials::digest(&token).to_vec())
        .execute(&mut *tx)
        .await?;
        Self::event(&mut tx, org, Some(user), user, "session.created").await?;
        tx.commit().await?;
        Ok(token)
    }

    async fn principal(tx: &mut Tx, org: Uuid, token: &str) -> Result<Principal> {
        let (user_id, administrator): (Uuid, bool) = sqlx::query_as(
            "SELECT s.user_id,m.role='administrator'
            FROM meet.sessions s JOIN meet.users u USING(org_id,user_id)
            JOIN meet.memberships m USING(org_id,user_id)
            WHERE s.org_id=$1 AND s.token_digest=$2 AND s.revoked_at IS NULL
            AND s.expires_at > clock_timestamp() AND u.verified_at IS NOT NULL
            AND u.disabled_at IS NULL AND m.revoked_at IS NULL FOR SHARE OF s,m,u",
        )
        .bind(org)
        .bind(credentials::digest(token).to_vec())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        Ok(Principal {
            user_id,
            administrator,
        })
    }

    pub async fn resolve(&self, org: Uuid, token: &str) -> Result<Principal> {
        let mut tx = self.scoped(org).await?;
        let principal = Self::principal(&mut tx, org, token).await?;
        tx.commit().await?;
        Ok(principal)
    }

    pub async fn logout(&self, org: Uuid, token: &str) -> Result<()> {
        let mut tx = self.scoped(org).await?;
        let user: Uuid = sqlx::query_scalar(
            "UPDATE meet.sessions SET revoked_at=clock_timestamp()
            WHERE org_id=$1 AND token_digest=$2 AND revoked_at IS NULL RETURNING user_id",
        )
        .bind(org)
        .bind(credentials::digest(token).to_vec())
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        Self::event(&mut tx, org, Some(user), user, "session.logout").await?;
        tx.commit().await?;
        Ok(())
    }

    async fn revoke_all(tx: &mut Tx, org: Uuid, user: Uuid) -> Result<()> {
        sqlx::query(
            "UPDATE meet.sessions SET revoked_at=clock_timestamp()
            WHERE org_id=$1 AND user_id=$2 AND revoked_at IS NULL",
        )
        .bind(org)
        .bind(user)
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    pub async fn revoke_member(&self, org: Uuid, actor_token: &str, member: Uuid) -> Result<()> {
        let mut tx = self.scoped(org).await?;
        let actor = Self::principal(&mut tx, org, actor_token).await?;
        if !actor.administrator {
            return Err(IdentityError::Denied);
        }
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM meet.memberships
            WHERE org_id=$1 AND user_id=$2 FOR UPDATE",
        )
        .bind(org)
        .bind(member)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        Self::revoke_all(&mut tx, org, member).await?;
        Self::event(
            &mut tx,
            org,
            Some(actor.user_id),
            member,
            "session.admin_revoked",
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Issue a single-use, email-bound organization enrollment invitation.
    /// Only an active organization administrator may issue enrollment invitations.
    /// Deliver the returned token strictly out-of-band; never include it in API responses.
    pub async fn issue_enrollment_invite(
        &self,
        org: Uuid,
        actor_token: &str,
        email: &str,
        administrator: bool,
    ) -> Result<String> {
        let address = normalize(email)?;
        let mut tx = self.scoped(org).await?;
        let actor = Self::principal(&mut tx, org, actor_token).await?;
        if !actor.administrator {
            return Err(IdentityError::Denied);
        }
        sqlx::query(
            "UPDATE meet.enrollment_invitations SET revoked_at=clock_timestamp()
            WHERE org_id=$1 AND email=$2 AND consumed_at IS NULL AND revoked_at IS NULL",
        )
        .bind(org)
        .bind(&address)
        .execute(&mut *tx)
        .await?;
        let token = secret()?;
        let role = if administrator {
            "administrator"
        } else {
            "member"
        };
        let invitation_id: Uuid = sqlx::query_scalar(
            "INSERT INTO meet.enrollment_invitations(org_id,issued_by,email,role,token_digest,expires_at)
            VALUES ($1,$2,$3,$4::meet.org_role,$5,now()+interval '24 hours')
            RETURNING invitation_id",
        )
        .bind(org)
        .bind(actor.user_id)
        .bind(&address)
        .bind(role)
        .bind(credentials::digest(&token).to_vec())
        .fetch_one(&mut *tx)
        .await?;
        Self::event(
            &mut tx,
            org,
            Some(actor.user_id),
            invitation_id,
            "identity.enrollment_invited",
        )
        .await?;
        tx.commit().await?;
        Ok(token)
    }

    /// Atomically redeem a single-use enrollment invitation to create a user and membership.
    /// Returns a verification challenge token for out-of-band delivery.
    pub async fn redeem_enrollment_invite(
        &self,
        org: Uuid,
        invite_token: &str,
        email: &str,
        password: &str,
    ) -> Result<String> {
        let address = normalize(email)?;
        let phc = self.password(password).await?;
        let mut tx = self.scoped(org).await?;
        let role: String = sqlx::query_scalar(
            "UPDATE meet.enrollment_invitations SET consumed_at=clock_timestamp()
            WHERE org_id=$1 AND token_digest=$2 AND email=$3
            AND consumed_at IS NULL AND revoked_at IS NULL
            AND expires_at > clock_timestamp()
            RETURNING role::text",
        )
        .bind(org)
        .bind(credentials::digest(invite_token).to_vec())
        .bind(&address)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        let user: Uuid = sqlx::query_scalar(
            "INSERT INTO meet.users(org_id,email,password_phc)
            VALUES ($1,$2,$3) ON CONFLICT DO NOTHING RETURNING user_id",
        )
        .bind(org)
        .bind(&address)
        .bind(phc)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(IdentityError::Denied)?;
        sqlx::query(
            "INSERT INTO meet.memberships(org_id,user_id,role) VALUES ($1,$2,$3::meet.org_role)",
        )
        .bind(org)
        .bind(user)
        .bind(role)
        .execute(&mut *tx)
        .await?;
        let challenge = Self::issue(&mut tx, org, user, "verify").await?;
        Self::event(
            &mut tx,
            org,
            Some(user),
            user,
            "identity.enrolled_by_invite",
        )
        .await?;
        tx.commit().await?;
        Ok(challenge)
    }
}
