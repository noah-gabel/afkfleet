//! The Microsoft accounts' tests (Plan.md Phase 9, ADR-0018), one binary so
//! the port's fake is shared without being compiled into several binaries:
//!
//! - [`support`]: the fake [`MicrosoftAuthProvider`](fleet_server::ports::msauth::MicrosoftAuthProvider),
//!   and the session-token service's setup.
//! - [`msauth_fake`]: the fake's own behavior.
//! - [`bedrock_fake`]: the same for a Bedrock account's sign-in (ADR-0072).
//! - [`bedrock_player`]: who a Bedrock account's player is stays in its sealed
//!   record (ADR-0072).
//! - [`bedrock_rules`]: what a host allows a Bedrock account (ADR-0074).
//! - [`session_tokens`]: the session-token service (P9.5).
//! - [`pace_fake`]: the pacing fake's own behavior.
//! - [`link_flows`]: the link flows and their routes (P9.4).
//! - [`offline`]: the offline accounts and their route (P9.7).
//! - [`views`]: what a viewer sees of the accounts (P9.6).
//! - [`review`]: approving and refusing a pending link (P9.6).
//! - [`delete`]: deleting an account (P9.6).
//! - [`grants`]: sharing an account (P9.6).
//! - [`authz_matrix`]: every route asked by every cast (P13.1), here because
//!   this binary already runs serve's own app over the fakes.
//! - [`manual`]: the user's hands-on check against Microsoft, which only the
//!   user runs (`just test-ms-account`).
//! - [`bedrock_check`]: the same for a Bedrock account's sign-in (`just
//!   test-ms-account-bedrock`; P18.54), and the tests of what it prints.
//!
//! Later Phase 9 groups add their service tests here.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

mod at_rest;
mod authz_matrix;
mod bedrock_check;
mod bedrock_fake;
mod bedrock_player;
mod bedrock_rules;
mod delete;
mod grant_candidates;
mod grants;
mod grants_review;
mod link_flows;
mod live_wiring;
mod manual;
mod metrics_wiring;
mod msauth_fake;
mod offline;
mod pace_fake;
mod review;
mod session_tokens;
mod support;
mod views;
