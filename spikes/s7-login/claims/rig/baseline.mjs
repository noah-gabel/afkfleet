// Puts several logins of our own translator's into one baseline (Baseline.java writes them, run.mjs calls this).

const PARTS = ["envelope", "client header", "client"];

export function merge(logins) {
  if (logins.length < 2) throw new Error("one login can't show what changes from login to login");
  const all = (name) => [...new Set(name)].sort();
  const merged = {
    about: "Our translator's Bedrock login, as it was in the rig with made-up accounts: ViaProxy 3.5.1 with the plugin of spikes/s7-login. No account exists there. A digest stands for a value our translator makes up; where there's none, the value was another one in each login or with each account.",
    logins: logins.length,
    shown: logins[0].shown,
    sorted: logins.every((login) => login.sorted),
  };
  for (const part of PARTS) {
    merged[part] = {};
    for (const path of all(logins.flatMap((login) => Object.keys(login[part])))) {
      const claims = logins.map((login) => login[part][path]);
      // Missing in one login and there in another: the comparison couldn't be trusted.
      if (claims.includes(undefined)) throw new Error(`${path} isn't in each of our logins`);
      const digests = all(claims.map((claim) => claim.digest));
      merged[part][path] = {
        types: all(claims.flatMap((claim) => claim.types)),
        formats: all(claims.flatMap((claim) => claim.formats)),
        ...(digests.length === 1 ? { digest: digests[0] } : {}),
      };
    }
  }
  return merged;
}
