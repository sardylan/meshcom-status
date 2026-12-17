# HTTP API Guidelines

These rules are binding for every HTTP API exposed by a program in this repository. Code review
enforces them. The web pages that use these APIs follow [`frontend.md`](frontend.md). They are language-agnostic; for Rust, the implementation rules (for example the use
of `axum`) are in [`rust.md`](rust.md).

The key words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119.

## 1. Payloads: JSON everywhere

- Every API request and response body is JSON (`Content-Type: application/json`). Error bodies
  too (§7).
- WebSocket messages are JSON as well: each message is one **text** frame holding one JSON object.
  Binary frames are not used.
- A WebSocket message SHOULD carry a `type` field naming its kind, so that both sides can dispatch
  on it without guessing from the shape of the payload.
- A request with a body of the wrong type is refused with `415 Unsupported Media Type`; a body that
  is not valid JSON, or does not match the expected shape, with `400 Bad Request` (or `422` when the
  JSON is well formed but its values are invalid).
- Field names use `snake_case`. Durations and sizes state their unit in the field name
  (`timeout_ms`, `size_bytes`).
- **Dates and times are ISO 8601 strings in UTC with the `Z` suffix** (the RFC 3339 profile),
  for example `2026-11-13T10:15:03Z` or `2026-11-13T10:15:03.123456Z`, in requests, responses,
  query parameters and WebSocket messages. Other offsets or local times are used only when a
  feature needs them, and are documented with that field. Never Unix numbers, never local time.
- Identifiers that are UUIDs are sent as lower-case strings in the canonical hyphenated form.
- Absent and `null` mean the same thing; a client MUST NOT need to tell them apart.

## 2. Stateless

The server is fully stateless towards its clients:

- Every request carries everything needed to serve it (including its credentials, §6). No
  server-side session, no session cookie, no state kept between two requests of the same client.
- Any instance of the service can serve any request, so instances can be added, removed or
  restarted freely and no sticky sessions are needed behind a load balancer.
- Persistent data lives in the program's storage (database, files, ...), never in the memory of a
  connection. A WebSocket connection MAY keep per-connection state (for example its
  subscriptions) only for its own lifetime; reconnecting re-sends whatever is needed.

## 3. RESTful, when applicable

Resource-oriented APIs follow REST:

- Paths name **resources**, as plural nouns: `/users`, `/users/{id}`, `/users/{id}/devices`. No
  verbs in paths for operations that map onto a method.
- Methods keep their HTTP meaning:

  | Method   | Use                                   | Safe | Idempotent |
  |----------|---------------------------------------|------|------------|
  | `GET`    | read a resource or a collection       | yes  | yes        |
  | `POST`   | create a resource in a collection     | no   | no         |
  | `PUT`    | replace a resource as a whole         | no   | yes        |
  | `PATCH`  | change part of a resource             | no   | no         |
  | `DELETE` | remove a resource                     | no   | yes        |

- `GET` never changes anything.
- A successful `POST` that creates a resource answers `201 Created` with a `Location` header and
  the new resource in the body.
- Filtering, sorting and paging use query parameters (`?limit=50&offset=100`), not path segments.

When an operation does not fit a resource (a command, a computation, a search with a large
query), a `POST` to an action path (`/devices/{id}/reboot`) is acceptable. Prefer a resource when
one exists.

## 4. Path layout

### 4.1 Check endpoints

Check endpoints report whether the service is working. They exist so that orchestrators, load
balancers and monitoring can probe the service without credentials.

- `/health` MUST always be present. Other check endpoints (for example `/ready`) MAY be added and
  follow the same rules.
- When the program serves HTTPS too, they answer on both HTTP and HTTPS (§10.1), unless the
  project requires a different behaviour.
- They live at the root of the server: not under the API prefix, not versioned, not
  authenticated.
- They answer `GET` (and `HEAD`) with **only** these status codes:
  - `204 No Content` when the check passes;
  - `500 Internal Server Error` when it fails.
- They have no body, so they are the one exception to §1. The reason for a failure is logged, not
  returned.
- They are cheap: they MUST NOT do slow or heavy work on every call, and MUST answer within a
  short, bounded time.

### 4.2 API prefix

All other endpoints live under a common prefix, `/api` by default. The prefix is a setting of the
program, so the service can be placed behind a reverse proxy under another path.

Under the prefix, endpoints are split by **audience**, not by authentication:

- `/api/public/...` — APIs meant for external clients (browsers, apps, third parties), whether or
  not they require authentication.
- `/api/private/...` — internal APIs meant for service-to-service calls, whether or not they
  require authentication. They are not meant to be reachable from outside; deployments SHOULD
  block them at the edge (reverse proxy, firewall), but the service MUST NOT rely on that alone
  for its security.

The audience is the first segment after the prefix, before the version and anything else, so that
one path rule on the reverse proxy exposes `/api/public/` and keeps every `/api/private/` endpoint
out, whatever its version.

### 4.3 Versions

Every API is versioned in the path, right after the audience segment. Versions are `v` followed by
an integer, starting from `v1`:

```
/api/public/v1/users
/api/private/v1/metrics
```

The version never comes before the audience: `/api/v1/public/users` is wrong.

- A version changes only for a **breaking** change: removing or renaming a field or endpoint,
  changing a type or a meaning, making an optional input required.
- Adding endpoints, optional request fields or response fields is not breaking. Clients MUST
  ignore response fields they do not know.
- When a new version is introduced, the previous one keeps working for a documented transition
  period before it is removed.
- Versions apply per audience: `public` and `private` evolve independently.

## 5. Status codes

Use the code that describes the outcome; do not answer `200` with an error in the body.

| Code  | When                                                                      |
|-------|---------------------------------------------------------------------------|
| `200` | success, with a body                                                      |
| `201` | resource created (§3)                                                     |
| `204` | success, no body                                                          |
| `400` | malformed request (syntax, missing parameter)                             |
| `401` | missing or invalid credentials (§6)                                       |
| `403` | valid credentials, but not allowed                                        |
| `404` | resource not found                                                        |
| `409` | conflict with the current state of the resource                           |
| `415` | request body is not JSON                                                  |
| `422` | well-formed request with invalid values                                   |
| `429` | rate limit exceeded                                                       |
| `500` | unexpected server failure                                                 |
| `503` | a dependency is temporarily unavailable                                   |

## 6. Authentication: JWT

Authenticated APIs use **JSON Web Tokens** (RFC 7519).

- The client sends the token on every request as `Authorization: Bearer <token>`. Tokens are not
  sent in query strings (they would end up in logs) and not in cookies (§2).
- WebSocket connections are authenticated once, at the upgrade request, with the same header. When
  a client cannot set headers, the first message after the upgrade carries the token instead, and
  the server closes the connection if it is missing or invalid.
- The server validates every token fully before trusting any claim:
  - the signature, with a key and **algorithm fixed by the server's configuration**. Tokens with
    `alg: none`, or with an algorithm other than the configured one, are refused;
  - `exp` (required) and `nbf` (when present), with a small, configured clock skew;
  - `iss` and `aud`, against configured values.
- A missing, malformed, expired or otherwise invalid token gives `401 Unauthorized` with a
  `WWW-Authenticate: Bearer` header. A valid token without the needed permissions gives
  `403 Forbidden`.
- Permissions are read from the token's claims (for example `sub` and a `scope` or `roles`
  claim); the server keeps no session for them (§2).
- Tokens are short-lived. Keys and secrets come from the configuration, never from the source code.
- Tokens, keys and secrets are never logged, not even partially, and never echoed in error bodies.

## 7. Errors

Error responses use the Problem Details format (RFC 9457), with
`Content-Type: application/problem+json`:

```json
{
  "type": "about:blank",
  "title": "Not Found",
  "status": 404,
  "detail": "device 42 does not exist"
}
```

- `status` repeats the HTTP status code; `title` is its short, fixed description; `detail`
  explains this occurrence in words a client developer can act on.
- Extra members MAY be added for machine-readable details (for example `errors` listing the
  invalid fields of a `422`).
- A `5xx` body MUST NOT expose internals (stack traces, SQL, file paths, upstream addresses). Those
  go to the logs.

## 8. Logging

### 8.1 The access log

- Every request is logged once, when it completes, in an **access log**: its own output,
  separate from the program's application log (a file of its own next to the program's log file,
  never mixed into it).
- **Format: the Combined Log Format** (as Apache's `combined` and nginx's default), with the
  request's duration added as the last field, so the usual tools (GoAccess, fail2ban, log
  shippers) read it as is:

  ```
  203.0.113.7 - - [09/Dec/2026:10:15:03 +0000] "GET /api/public/v1/status HTTP/1.1" 200 1234 "https://app.example/" "Mozilla/5.0 (X11; Linux x86_64)" 0.012
  ```

  | Field          | Content                                                                        |
  |----------------|--------------------------------------------------------------------------------|
  | client         | the client's IP address (§8.2), `-` when unknown                               |
  | ident, user    | `-` and `-`                                                                    |
  | time           | when the request arrived, `[dd/Mon/yyyy:HH:MM:SS +0000]`, always UTC           |
  | request        | `"METHOD target PROTOCOL"`, the target with its query string                   |
  | status         | the status code sent                                                           |
  | bytes          | the size of the body sent, `-` when none or unknown (streams, upgrades)        |
  | referer, agent | `"Referer"`, `"User-Agent"`, `"-"` when missing                                |
  | duration       | seconds from the request to the answer, three decimals                         |

  Inside quotes, `"` and `\` are escaped with a `\`, and control characters and bytes outside
  printable ASCII as `\xHH`, so a client cannot forge a line or a field.
- The application log's line rules (a leading RFC 3339 timestamp, a level) do not apply to the
  access log: it keeps its standard format.
- The access log has its own settings like the other outputs: enabled, level and file name. When
  it is disabled, its lines go to standard output in the same format (the usual place for a
  container), and never to the application log.
- Check endpoints (§4.1) are logged at a lower level (`debug`) than other requests (`info`), so
  that frequent probes do not flood the log.
- The query string, the Referer and the User-Agent are logged: query strings never carry
  credentials (§6), and the client's address and agent are what an access log is for. Other
  headers and bodies are logged only when they cannot contain credentials or personal data.

### 8.2 The client's address behind a reverse proxy

- By default the client is the peer of the connection.
- A setting lists the headers that carry the real client's address (`X-Forwarded-For`,
  `X-Real-IP`, `Forwarded`), by default `X-Forwarded-For`, with a value that reads no header.
  Another lists the trusted proxies (addresses or CIDR blocks), by default the loopback
  addresses. The default is safe: only a proxy on the same host is believed.
- The headers are read **only when the peer is a trusted proxy**, since any client can send
  them. The first listed header present in the request is used; the others are ignored.
- A header with several addresses (`X-Forwarded-For`, or the `for=` of each `Forwarded`
  element, RFC 7239) is read from the right: the client is the rightmost address that is not a
  trusted proxy (the leftmost ones are written by the client and may be forged). When every
  address is trusted, the leftmost one is the client.
- A value that is not an IP address (with or without a port) is not trusted: the peer is logged.

## 9. Compression

Responses are compressed with the content codings of RFC 9110 §8.4, chosen from the request's
`Accept-Encoding` (RFC 9110 §12.5.3).

### 9.1 Codings and negotiation

- The codings offered are `br` (Brotli), `zstd` (RFC 9659), `gzip`, and `identity` (no
  compression). `deflate` and `compress` are not offered; `x-gzip` is understood as `gzip`.
- The coding sent is the one with the highest weight (`q`) in `Accept-Encoding`. `q=0` excludes a
  coding; `*` gives its weight to every coding not listed. On equal weights the smallest output
  wins: `br`, then `zstd`, then `gzip`, then `identity`.
- `identity` is acceptable unless the client excludes it (`identity;q=0`, or `*;q=0` without
  `identity`), but when the client does not list it, it is only the fallback: any coding the
  client lists wins over it. Without `Accept-Encoding`, the response is not compressed.
- When nothing the server offers is acceptable, the response is sent uncompressed rather than
  refused with `406`: every client can read it.

### 9.2 Headers

- A compressed response carries `Content-Encoding` with the coding used. `Content-Type` stays the
  type of the content itself.
- Every response whose body can differ by coding carries `Vary: Accept-Encoding`, the uncompressed
  ones too, so that shared caches keep the forms apart.
- An `ETag`, if used, MUST differ between codings of the same content (for example a suffix per
  coding), since the bytes differ.

### 9.3 What is compressed

- Only types that compress: text (`text/*`), JavaScript, JSON, XML, SVG, WebAssembly. Files already
  compressed (images other than SVG, fonts such as WOFF2, audio, video, archives) are sent as they
  are, with no `Content-Encoding`.
- **Static files** (the web front end) are compressed at the **maximum level** of each coding
  (Brotli 11, zstd 19, gzip 9), **once**: stored compressed, or computed on the first request and
  kept for the life of the process. They are never compressed again on each request.
- `zstd` uses a window of at most 8 MiB, the largest that HTTP clients are required to decode
  (RFC 9659 §3). Brotli uses at most the standard 24-bit window.
- **Dynamic responses** (API JSON) are not compressed by default. A program MAY compress large
  ones on the fly at a fast level, and MUST NOT compress a response that mixes a secret (a token,
  a CSRF value) with content an attacker can influence (BREACH).
- WebSocket messages are not compressed by default; `permessage-deflate` (RFC 7692) MAY be enabled
  where messages are large.
- Request bodies are not compressed. A request with a `Content-Encoding` the endpoint does not
  document is refused with `415 Unsupported Media Type`.

## 10. HTTPS and response headers

### 10.1 HTTPS

A program that serves HTTP itself (not only behind a reverse proxy) MUST be able to serve
HTTPS as well, configured by its own settings:

| Setting | Meaning | Default |
|---------|---------|---------|
| `web.https.enabled` | serve HTTPS too | `false` |
| `web.https.port` | the HTTPS port, on the same address as plain HTTP | `8443` |
| `web.https.redirect` | with HTTPS on, plain HTTP redirects to HTTPS | `true` |
| `web.https.certificate` | PEM file: the server's certificate followed by the intermediate ones | `fullchain.pem` |
| `web.https.private_key` | PEM file: its private key (PKCS #8, PKCS #1 or SEC1) | `privkey.pem` |

- HTTPS is **off by default**: a program starts with no certificate. Plain HTTP keeps its own
  listen address and port; HTTPS adds a second listener.
- The file names are those of the common ACME clients, so a renewed certificate is a copy away.
  Relative paths are from the working directory. Both files are read at start, before
  listening: when they cannot be read, hold no certificate or key, or do not match, the program
  does not start (no silent fallback to plain HTTP). A renewal takes a restart (or a reload, if
  the program has one).
- **Default ports**: `8080` for plain HTTP (the listen address `0.0.0.0:8080`) and `8443` for
  HTTPS. A project MAY choose others when it needs to (for example several programs meant to
  run on the same machine, whose defaults must not collide), and documents them. The HTTPS port
  MUST differ from the HTTP one.
- TLS 1.2 and 1.3 only. ALPN offers the HTTP versions the server speaks (`http/1.1` when
  WebSocket endpoints upgrade from HTTP/1.1). A client's handshake has a bounded time (about
  10 s); a slow handshake MUST NOT hold up other connections.
- **Post-quantum key exchange.** TLS 1.3 MUST offer the hybrid group `X25519MLKEM768`
  (ML-KEM-768, FIPS 203, together with X25519) and prefer it over the classical groups, which
  stay for clients without it. This protects today's traffic against being recorded and
  decrypted later by a quantum computer. TLS 1.2 has no post-quantum key exchange and is kept
  only for old clients. Certificates stay classical (ECDSA or RSA) until clients accept
  post-quantum signatures. The same applies when the program is the client of another HTTPS
  service.
- **Redirect**: with HTTPS on and `redirect` true, every plain HTTP request is answered with
  `307 Temporary Redirect` (it keeps the method and the body) to the same URL over HTTPS: the
  request's host (from `Host`, without its port), the HTTPS port (left out when it is 443),
  the same path and query. A request without a usable `Host` gets `400`. The check endpoints
  (§4.1) are **not** redirected: probes keep working on plain HTTP. With `redirect` false, both
  serve the same routes.
- **Check endpoints on both**: with HTTPS on, `/health` (and any other check endpoint) answers
  over plain HTTP **and** over HTTPS, with or without the redirect, unless the project requires
  otherwise and documents it.
- Redirects are logged in the access log (§8) like any other answer.
- Front ends build their WebSocket and API URLs from the page's own origin, so `wss://` follows
  `https://` without a setting.

### 10.2 Response headers

A program that serves HTTP MUST have a `[web.headers]` section: headers added to every answer,
over HTTP and HTTPS (redirects, errors and check endpoints included). It is **empty by
default**.

```toml
[web.headers]
"Strict-Transport-Security" = "max-age=31536000"
"X-Frame-Options" = "DENY"
```

- Names MUST be valid header names, each given once (compared without case); values valid header
  values. An invalid section stops the program at start, with the setting named.
- A header the answer already has is **kept**: the configured value is only a default for the
  answers without it (the server's `Content-Type`, `Cache-Control`, `Vary`... are never
  replaced).
- Headers that frame the answer are refused: `Connection`, `Content-Encoding`,
  `Content-Length`, `Content-Type`, `Keep-Alive`, `Location`, `TE`, `Trailer`,
  `Transfer-Encoding`, `Upgrade`.
- On the command line the section is a repeatable `--web-header "Name: value"`; in the
  environment, one `Name: value` per line. Either replaces the file's whole section (the
  layering of [`rust.md`](rust.md) §3).
- Security headers (`Strict-Transport-Security`, `Content-Security-Policy`, ...) are set here
  by whoever deploys the program, not hard-coded: HSTS in particular only makes sense once
  HTTPS is in place for good.
