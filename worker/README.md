# Key service

A Cloudflare Worker that lets a contributor without a GitHub account propose to
[Build Order Base](https://github.com/cketiel/buildorderbase) with a key given by the owner
(see [MAINTENANCE.md](../docs/MAINTENANCE.md), stage 6).

- `POST /propose` takes a proposal and a key. It checks the key and runs the one-file rules of
  `check.py`: only `builds/**.bo` and `help/<lang>/builds/*.md`, at most 20 files of 200 KB, and
  20 proposals a day per key. Then it opens the pull request from the bot account's fork, naming the
  contributor (door `key`). The pull request still runs `check.py` in full.
- `GET /proposals?key=…` lists the proposals sent with a key and their state.
- `GET /admin` is the owner's page to create, suspend, reactivate and revoke keys. A new key is shown
  once, as `KEY@address`, which is what the contributor copies into Build Order Studio
  (**Database → Propose with a key…**).

Keys are stored as their SHA-256 in Workers KV; the key itself is never kept.

## Deploying (once)

You need a free Cloudflare account and a GitHub account for the bot (for example
`buildorderstudio-bot`).

1. On the bot account, create a classic token with the `public_repo` scope.
2. In this folder:

   ```powershell
   npx wrangler login
   npx wrangler kv namespace create KEYS
   ```

   Put the id it prints in `wrangler.toml`.
3. Set the secrets:

   ```powershell
   npx wrangler secret put GITHUB_TOKEN
   npx wrangler secret put ADMIN_TOKEN
   ```

4. Deploy:

   ```powershell
   npx wrangler deploy
   ```

   The address is `https://buildorderstudio-keys.<your-subdomain>.workers.dev`. Open `/admin` there,
   enter the `ADMIN_TOKEN` and create the first key.

The free plan covers 100 000 requests a day. A proposal takes about ten.

## Tests

```powershell
node --test test
```

They check the rules, and the whole service with a fake KV store and a fake GitHub.
