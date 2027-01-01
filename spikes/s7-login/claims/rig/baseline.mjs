// Puts several logins of our own translator's into one baseline (Baseline.java writes them, run.mjs calls this).

const PARTS = ["envelope", "client header", "client"];
const ASKED = ["line", "query", "header", "body"];

export function merge(logins) {
  if (logins.length < 2) throw new Error("one login can't show what changes from login to login");
  const all = (name) => [...new Set(name)].sort();
  const merged = {
    about:
      "Our translator's Bedrock login and the HTTP requests before it, as they were in the rig with made-up accounts: ViaProxy 3.5.1 with the plugin of spikes/s7-login. No account exists there. A digest stands for a value our translator makes up; where there's none, the value was another one in each login or with each account.",
    logins: logins.length,
    shown: logins[0].shown,
    sorted: logins.every((login) => login.sorted),
  };
  const one = (parts) => {
    const claims = {};
    for (const path of all(parts.flatMap((part) => Object.keys(part)))) {
      const each = parts.map((part) => part[path]);
      // Missing in one login and there in another: the comparison couldn't be trusted.
      if (each.includes(undefined)) throw new Error(`${path} isn't in each of our logins`);
      const digests = all(each.map((claim) => claim.digest));
      claims[path] = {
        types: all(each.flatMap((claim) => claim.types)),
        formats: all(each.flatMap((claim) => claim.formats)),
        ...(digests.length === 1 && digests[0] !== undefined ? { digest: digests[0] } : {}),
      };
    }
    return claims;
  };
  for (const part of PARTS) merged[part] = one(logins.map((login) => login[part]));
  const order = JSON.stringify(logins[0].names);
  if (logins.some((login) => JSON.stringify(login.names) !== order))
    throw new Error("our logins' claims aren't in the same order each time");
  merged.names = logins[0].names;
  merged.requests = {};
  const kinds = JSON.stringify(Object.keys(logins[0].requests));
  if (logins.some((login) => JSON.stringify(Object.keys(login.requests)) !== kinds))
    throw new Error("our logins don't send the same requests");
  for (const kind of Object.keys(logins[0].requests)) {
    const requests = logins.map((login) => login.requests[kind]);
    const names = JSON.stringify(requests[0].names);
    if (requests.some((request) => JSON.stringify(request.names) !== names))
      throw new Error(`${kind} hasn't the same names in the same order each time`);
    merged.requests[kind] = { names: requests[0].names };
    for (const part of ASKED)
      merged.requests[kind][part] = one(requests.map((request) => request[part]));
  }
  return merged;
}
