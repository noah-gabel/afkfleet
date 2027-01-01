//! [`OfflineCredentials`]: session credentials in standalone mode.

use core::future::Future;

use fleet_core::bot::BotAccount;
use fleet_core::mc::{
    CredentialError, GrantedSession, SessionCredentialProvider, SessionCredentials, SessionRequest,
};

/// The standalone agent's [`SessionCredentialProvider`] (Plan.md P4.3;
/// ADR-0013).
///
/// An offline account logs in with its name, which needs no server and no
/// token. An online account needs a Minecraft session that only the server
/// can issue (P10.6), and a Bedrock account a login of the server's too
/// (ADR-0067), so either is refused for good: the bot goes to
/// `Failed(SessionDenied)`. The standalone config allows offline accounts
/// only (P5.1), so that's a safety net.
#[derive(Debug, Clone, Copy, Default)]
pub struct OfflineCredentials;

impl SessionCredentialProvider for OfflineCredentials {
    fn session(
        &self,
        request: SessionRequest,
    ) -> impl Future<Output = Result<GrantedSession, CredentialError>> + Send {
        core::future::ready(match request.account {
            BotAccount::Offline(username) => Ok(SessionCredentials::Offline { username }.into()),
            BotAccount::Online(_) | BotAccount::Bedrock(_) => {
                Err(CredentialError { retryable: false })
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn request(account: BotAccount, fresh: bool) -> SessionRequest {
        SessionRequest {
            bot_id: "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
            account,
            fresh,
        }
    }

    fn offline_account() -> BotAccount {
        BotAccount::Offline("AfkBot1".parse().unwrap())
    }

    fn online_account() -> BotAccount {
        BotAccount::Online("018bcfe5-6800-7cdc-8dcd-cdcdcdcdcdcd".parse().unwrap())
    }

    fn bedrock_account() -> BotAccount {
        BotAccount::Bedrock("018bcfe5-6800-7cdc-8dcd-cdcdcdcdcdcd".parse().unwrap())
    }

    #[rstest]
    #[case::normal(false)]
    #[case::fresh(true)]
    #[tokio::test]
    async fn an_offline_account_logs_in_with_its_name(#[case] fresh: bool) {
        let result = OfflineCredentials
            .session(request(offline_account(), fresh))
            .await;

        let Ok(GrantedSession::Java(SessionCredentials::Offline { username })) = result else {
            panic!("expected offline credentials, got {result:?}");
        };
        assert_eq!(username.as_str(), "AfkBot1");
    }

    #[rstest]
    #[case::online(online_account(), false)]
    #[case::online_fresh(online_account(), true)]
    #[case::bedrock(bedrock_account(), false)]
    #[case::bedrock_fresh(bedrock_account(), true)]
    #[tokio::test]
    async fn an_account_the_server_must_log_in_is_refused_for_good(
        #[case] account: BotAccount,
        #[case] fresh: bool,
    ) {
        let result = OfflineCredentials.session(request(account, fresh)).await;

        assert_eq!(result.err(), Some(CredentialError { retryable: false }));
    }
}
