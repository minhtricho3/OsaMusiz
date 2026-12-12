# SoundCloud API Configuration Guide

OsaMusiz integrates strictly with the **official SoundCloud API** (`https://api.soundcloud.com` and `https://secure.soundcloud.com`) in compliance with the [SoundCloud Developer Guide](https://developers.soundcloud.com/docs/api/guide).

No scraping, no DRM bypass, and no hardcoded Client Secrets are ever used.

---

## Option A — Direct Desktop Sign-In (OAuth 2.1 Authorization Code + PKCE)

Best for personal use without hosting a backend server.

1. Visit the SoundCloud Developer Portal and register an application.
2. Add the following **Redirect URI** in your SoundCloud app settings:
   ```
   http://127.0.0.1:43821/callback
   ```
3. Copy your **Client ID** (you do **not** need to enter your Client Secret in the desktop app).
4. Open **OsaMusiz → Settings → SoundCloud**.
5. Paste your **SoundCloud Public Client ID** and click **Connect SoundCloud**.
6. Complete sign-in in your browser. OsaMusiz stores your access and refresh tokens locally in SQLite and refreshes them automatically before expiration.

---

## Option B — Shared OsaMusiz Backend Server (Client Credentials)

Best when distributing OsaMusiz to friends so they can search SoundCloud without registering their own SoundCloud Developer App.

1. On your server, copy `server/.env.example` to `server/.env`:
   ```env
   BIND_ADDR=127.0.0.1:8787
   SOUNDCLOUD_CLIENT_ID=your_client_id
   SOUNDCLOUD_CLIENT_SECRET=your_client_secret
   CACHE_TTL_SECS=300
   RATE_LIMIT_PER_MIN=60
   ```
2. Start `osamusiz-server` behind HTTPS (see [VPS_DEPLOYMENT.md](VPS_DEPLOYMENT.md)).
3. In **OsaMusiz → Settings → OsaMusiz Backend Server**, enter your server URL (e.g. `https://music-api.yourdomain.com`) and click **Test Connection**.

---

## Track Availability & Attribution

OsaMusiz respects SoundCloud's track access flags:
- **PLAYABLE**: Streamed directly through the Rust Audio Engine.
- **PREVIEW**: Marked with a `Preview` badge; plays the official preview stream.
- **BLOCKED**: Marked `Unavailable`; provides a direct **Open on SoundCloud** link to respect rights-holder restrictions.
