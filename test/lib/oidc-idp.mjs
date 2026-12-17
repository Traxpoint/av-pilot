// Minimaler OpenID-Connect-Anbieter (IdP) für Tests: Discovery, JWKS, Authorize, Token.
// Signiert ID-Tokens mit RS256. Benutzer und Claims kommen aus setUser().
import { createServer } from "node:http";
import { generateKeyPairSync, createSign } from "node:crypto";

const b64u = (b) => Buffer.from(b).toString("base64url");

export async function oidcIdp({ clientId = "avpilot" } = {}) {
  const { privateKey, publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
  const jwk = { ...publicKey.export({ format: "jwk" }), use: "sig", kid: "test-key-1", alg: "RS256" };
  const nonces = new Map();
  let user = { sub: "alice", preferred_username: "alice", email: "alice@example.com", groups: ["av-admins"] };
  let tamper = null; // z. B. "aud" oder "sig" für Negativtests
  let issuer;
  const sign = (payload) => {
    const head = b64u(JSON.stringify({ alg: "RS256", typ: "JWT", kid: jwk.kid }));
    const body = b64u(JSON.stringify(payload));
    const s = createSign("RSA-SHA256").update(`${head}.${body}`).sign(privateKey);
    if (tamper === "sig") s[0] ^= 0xff;
    return `${head}.${body}.${b64u(s)}`;
  };
  const srv = createServer((req, res) => {
    const json = (o, st = 200) => (res.writeHead(st, { "content-type": "application/json" }), res.end(JSON.stringify(o)));
    const u = new URL(req.url, issuer);
    if (req.method === "GET" && u.pathname === "/.well-known/openid-configuration")
      return json({ issuer, authorization_endpoint: issuer + "/authorize", token_endpoint: issuer + "/token", jwks_uri: issuer + "/jwks" });
    if (req.method === "GET" && u.pathname === "/jwks") return json({ keys: [jwk] });
    if (req.method === "GET" && u.pathname === "/authorize") {
      // „Benutzer meldet sich am IdP an“: Code = state, Nonce an den Code binden
      nonces.set(u.searchParams.get("state"), u.searchParams.get("nonce"));
      // Echter Browser (Navigation): wie ein IdP direkt zur App zurückleiten
      if ((req.headers.accept || "").includes("text/html")) {
        const back = new URL(u.searchParams.get("redirect_uri"));
        back.searchParams.set("code", u.searchParams.get("state"));
        back.searchParams.set("state", u.searchParams.get("state"));
        res.writeHead(302, { location: back.toString() });
        return res.end();
      }
      return json({ code: u.searchParams.get("state") });
    }
    if (req.method === "POST" && u.pathname === "/token") {
      let b = "";
      req.on("data", (d) => (b += d));
      req.on("end", () => {
        const code = new URLSearchParams(b).get("code");
        const now = Math.floor(Date.now() / 1000);
        const claims = { iss: issuer, aud: tamper === "aud" ? "fremder-client" : clientId, nonce: nonces.get(code) || "", iat: now, exp: now + 600, ...user };
        json({ id_token: sign(claims), access_token: "test-access", token_type: "Bearer" });
      });
      return;
    }
    json({ error: "not found" }, 404);
  });
  await new Promise((r) => srv.listen(0, "127.0.0.1", r));
  issuer = `http://127.0.0.1:${srv.address().port}`;
  return {
    issuer,
    clientId,
    setUser: (u) => (user = u),
    setTamper: (t) => (tamper = t),
    close: () => new Promise((r) => srv.close(r)),
  };
}
