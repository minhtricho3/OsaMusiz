# OsaMusiz Backend Server — VPS Deployment Guide

The OsaMusiz Backend Server (`server/`) is a lightweight Rust + Axum service that handles SoundCloud Client Credentials OAuth, Search Proxy, bounded TTL Metadata Caching, and per-IP Rate Limiting.

## Requirements
- Linux VPS (Ubuntu 22.04+ / Debian 12+, 512MB+ RAM is plenty)
- Domain name pointing to your VPS IP (for automatic HTTPS via Caddy)

---

## 1. Build on VPS

```bash
# Install Rust if not present
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

# Build release binary
cd /opt/osamusiz/server
cargo build --release
```

The compiled binary is at `/opt/osamusiz/server/target/release/osamusiz-server`.

---

## 2. Configure Environment

```bash
cp .env.example .env
chmod 600 .env
nano .env
```

Set:
```env
BIND_ADDR=127.0.0.1:8787
SOUNDCLOUD_CLIENT_ID=your_client_id
SOUNDCLOUD_CLIENT_SECRET=your_client_secret
CACHE_TTL_SECS=300
RATE_LIMIT_PER_MIN=60
```

---

## 3. Run as a `systemd` Service

Create `/etc/systemd/system/osamusiz-server.service`:

```ini
[Unit]
Description=OsaMusiz Backend API Server
After=network.target

[Service]
Type=simple
WorkingDirectory=/opt/osamusiz/server
ExecStart=/opt/osamusiz/server/target/release/osamusiz-server
Restart=always
RestartSec=3
EnvironmentFile=/opt/osamusiz/server/.env

[Install]
WantedBy=multi-user.target
```

Enable and start:
```bash
sudo systemctl daemon-reload
sudo systemctl enable --now osamusiz-server
sudo systemctl status osamusiz-server
```

---

## 4. Enable Automatic HTTPS with Caddy

Install Caddy and configure `/etc/caddy/Caddyfile`:

```caddy
api.osamusiz.yourdomain.com {
    reverse_proxy 127.0.0.1:8787
}
```

Reload Caddy:
```bash
sudo systemctl reload caddy
```

Verify health endpoint:
```bash
curl https://api.osamusiz.yourdomain.com/api/v1/health
```

---

## 5. Offline Fallback

If your VPS is offline or unreachable, the OsaMusiz desktop app continues operating seamlessly in **Local Mode** with zero disruption to local playback.
