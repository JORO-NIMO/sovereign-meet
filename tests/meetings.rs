#![cfg(feature = "identity")]
use grafana::{
    identity::{Identity, IdentityError},
    meetings::Meetings,
};
use sqlx::{postgres::PgPoolOptions, types::Uuid};
use std::{env, sync::Arc};

// Invoked only by the disposable PostgreSQL harness with synthetic identities.
#[tokio::test]
#[ignore = "requires the isolated scripts/test_postgres.py fixture"]
async fn meetings_consent_lifecycle() {
    let pool = PgPoolOptions::new()
        .max_connections(3)
        .connect(&env::var("MEET_FIXTURE_DATABASE").expect("missing isolated fixture"))
        .await
        .unwrap();
    let identity = Arc::new(Identity::new(pool.clone()).await.unwrap());
    let meetings = Meetings::new(identity.clone());
    let north = Uuid::from_u128(0x10000000000040008000000000000001);
    let south = Uuid::from_u128(0x10000000000040008000000000000002);

    // Enroll and verify host, guest, and late joiner in north (recording enabled in fixture).
    let pass = "meeting synthetic passphrase";
    let mut tokens = Vec::new();
    let mut ids = Vec::new();
    for email in [
        "host@example.invalid",
        "guest@example.invalid",
        "late@example.invalid",
    ] {
        let ch = identity.enroll(north, email, pass).await.unwrap();
        identity.verify(north, &ch).await.unwrap();
        let tok = identity.login(north, email, pass).await.unwrap();
        let p = identity.resolve(north, &tok).await.unwrap();
        tokens.push(tok);
        ids.push(p.user_id);
    }
    let (host_tok, guest_tok, late_tok) = (&tokens[0], &tokens[1], &tokens[2]);
    let (guest_id, late_id) = (ids[1], ids[2]);

    // Host creates meeting; guest joins and is admitted.
    let meeting_id = meetings.create_meeting(north, host_tok).await.unwrap();
    // Cross-tenant join fails.
    assert!(matches!(
        meetings.join_meeting(south, guest_tok, meeting_id).await,
        Err(IdentityError::Denied)
    ));
    meetings
        .join_meeting(north, guest_tok, meeting_id)
        .await
        .unwrap();
    // Unadmitted guest cannot view consent status or request ballot.
    assert!(meetings
        .consent_status(north, guest_tok, meeting_id)
        .await
        .is_err());
    assert!(meetings
        .request_consent_ballot(north, guest_tok, meeting_id)
        .await
        .is_err());
    // Host admits guest -> roster_revision increments to 1.
    let rev1 = meetings
        .admit_participant(north, host_tok, meeting_id, guest_id)
        .await
        .unwrap();
    assert_eq!(rev1, 1);

    // Non-host guest cannot open a recording consent ballot.
    assert!(meetings
        .request_consent_ballot(north, guest_tok, meeting_id)
        .await
        .is_err());

    // Host opens ballot; both host and guest are eligible voters.
    let ballot1 = meetings
        .request_consent_ballot(north, host_tok, meeting_id)
        .await
        .unwrap();
    // Unadmitted late joiner cannot vote.
    assert!(meetings
        .vote_consent(north, late_tok, meeting_id, ballot1, true)
        .await
        .is_err());
    meetings
        .vote_consent(north, host_tok, meeting_id, ballot1, true)
        .await
        .unwrap();
    // Duplicate vote from host is rejected!
    assert!(meetings
        .vote_consent(north, host_tok, meeting_id, ballot1, true)
        .await
        .is_err());
    let st = meetings
        .consent_status(north, host_tok, meeting_id)
        .await
        .unwrap();
    assert!(!st.unanimous);
    assert_eq!(st.eligible_voters, 2);
    assert_eq!(st.approved_voters, 1);
    // Recording cannot start before unanimous consent.
    assert!(meetings
        .start_recording(north, host_tok, meeting_id, ballot1, 30)
        .await
        .is_err());

    // Guest approves -> unanimous! Recording can now start.
    meetings
        .vote_consent(north, guest_tok, meeting_id, ballot1, true)
        .await
        .unwrap();
    let st = meetings
        .consent_status(north, guest_tok, meeting_id)
        .await
        .unwrap();
    assert!(st.unanimous);
    let rec1 = meetings
        .start_recording(north, host_tok, meeting_id, ballot1, 30)
        .await
        .unwrap();

    // Late joiner joins and is admitted -> invalidates open ballot AND stops active recording!
    meetings
        .join_meeting(north, late_tok, meeting_id)
        .await
        .unwrap();
    let rev2 = meetings
        .admit_participant(north, host_tok, meeting_id, late_id)
        .await
        .unwrap();
    assert_eq!(rev2, 2);
    // Active recording was automatically stopped on roster change, so stopping again is denied.
    assert!(meetings
        .stop_recording(north, host_tok, meeting_id, rec1)
        .await
        .is_err());
    let st = meetings
        .consent_status(north, host_tok, meeting_id)
        .await
        .unwrap();
    assert!(!st.unanimous);
    assert!(st.ballot_id.is_none());

    // New ballot with 3 participants; guest approves then revokes -> closes ballot!
    let ballot2 = meetings
        .request_consent_ballot(north, host_tok, meeting_id)
        .await
        .unwrap();
    meetings
        .vote_consent(north, guest_tok, meeting_id, ballot2, true)
        .await
        .unwrap();
    meetings
        .revoke_consent(north, guest_tok, meeting_id, ballot2)
        .await
        .unwrap();
    let st = meetings
        .consent_status(north, host_tok, meeting_id)
        .await
        .unwrap();
    assert!(!st.unanimous);
    assert!(st.ballot_id.is_none());

    // Organization with recording_enabled = false (south) fails closed on ballot request.
    let south_ch = identity
        .enroll(south, "southhost@example.invalid", pass)
        .await
        .unwrap();
    identity.verify(south, &south_ch).await.unwrap();
    let south_tok = identity
        .login(south, "southhost@example.invalid", pass)
        .await
        .unwrap();
    let south_meeting = meetings.create_meeting(south, &south_tok).await.unwrap();
    assert!(matches!(
        meetings
            .request_consent_ballot(south, &south_tok, south_meeting)
            .await,
        Err(IdentityError::Denied)
    ));

    pool.close().await;
}
