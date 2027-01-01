# Part E1, an account's edition: the answers to its plan's questions

The plan is [part-e1-plan.md](part-e1-plan.md); its section 10 has the questions. Answered on 2026-12-31.

| Question | Answer |
|---|---|
| 1. The migration without a rebuild, the Xbox ID in `mc_uuid` in the plan's form | Yes. One function in `infra/sqlite` turns one into the other, both ways, with a property test, and a test holds that no Java or offline UUID the server can make has that form |
| 2. Going back to the last release needs the backup's restore | Accepted. The runbook says so first and plainly, with the steps; the release's notes get the sentence. No maintenance command for a lossless way back |
| 3. A route of its own for linking a Bedrock account | Yes (second pull request) |
| 4. A Member gets 404 also while Bedrock is on | Yes |
| 5. The app learns that it's on from a field in `/me`, for an Admin and the Owner only | Yes |
| 6. The label only on Bedrock accounts in E1 | **No: the maintainer decided on 2026-12-31 that every account carries it, "Java" too.** It comes with E1's third pull request |
| 7. No sharing of a Bedrock account, and a demoted Admin's Bedrock bot stops, until E2 | Yes |
| 8. A sign-in without a readable gamertag refuses the link, for now | Yes; the maintainer's check with a real account shows the name's form |
| 9. 422 at the address field for a server that isn't on the list | Yes |
| 10. On with an empty list: start with a warning | Yes |
| 11. The audit entry holds the Xbox ID and "bedrock" | Yes, as Java's holds the UUID |
| 12. Who sees a transfer and its address | **The Owner and Admins, with the address; Members don't see it** (the maintainer, 2026-12-31). Not built in the first pull request |
| 13. The scripted sign-in for the tests | Whoever needs it first brings it, in the tests' shared support |

**The ADR for it is 0074,** not written yet.

**For the first pull request:** the last release's agent beside a server with one Bedrock bot and one Java bot, with the rule held and broken on purpose, needs a container run; everything else doesn't. Nothing in it may open Bedrock to anyone: no route, no switch, no screen.
