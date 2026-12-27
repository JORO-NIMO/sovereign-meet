#![cfg(feature = "identity")]
use grafana::identity::{Identity, IdentityError};
use sqlx::{postgres::PgPoolOptions, types::Uuid};
use std::env;

// Invoked only by the disposable PostgreSQL harness with synthetic identities.
#[tokio::test]
#[ignore = "requires the isolated scripts/test_postgres.py fixture"]
async fn identity_lifecycle() {
    let pool = PgPoolOptions::new()
        .max_connections(3)
        .connect(&env::var("MEET_FIXTURE_DATABASE").expect("missing isolated fixture"))
        .await
        .unwrap();
    let service = Identity::new(pool.clone()).await.unwrap();
    let north = Uuid::from_u128(0x10000000000040008000000000000001);
    let south = Uuid::from_u128(0x10000000000040008000000000000002);
    let email = "isolated@example.invalid";
    let password = "isolated synthetic passphrase";
    let challenge = service.enroll(north, email, password).await.unwrap();
    assert!(matches!(
        service.login(north, email, password).await,
        Err(IdentityError::Denied)
    ));
    assert!(service.verify(south, &challenge).await.is_err());
    service.verify(north, &challenge).await.unwrap();
    assert!(service.verify(north, &challenge).await.is_err());
    assert!(service
        .login(north, email, "invalid synthetic passphrase")
        .await
        .is_err());
    let token = service.login(north, email, password).await.unwrap();
    let user = service.resolve(north, &token).await.unwrap();
    assert!(!user.administrator);
    assert!(service.resolve(south, &token).await.is_err());
    let other = service.login(north, email, password).await.unwrap();
    assert!(service
        .revoke_member(north, &token, user.user_id)
        .await
        .is_err());
    service.logout(north, &other).await.unwrap();
    assert!(service.resolve(north, &other).await.is_err());
    let reset = service.request_reset(north, email).await.unwrap();
    let next = "new synthetic passphrase";
    let (a, b) = tokio::join!(
        service.reset(north, &reset, next),
        service.reset(north, &reset, next)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    assert!(service.resolve(north, &token).await.is_err());
    assert!(service.login(north, email, password).await.is_err());
    let fresh = service.login(north, email, next).await.unwrap();
    assert_eq!(
        service.resolve(north, &fresh).await.unwrap().user_id,
        user.user_id
    );
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM meet.users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    pool.close().await;
}
