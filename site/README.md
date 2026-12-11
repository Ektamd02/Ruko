# Ruko landing page

A single static page (`index.html`) with a built-in address checker that reads
the Ruko Registry on Stellar testnet (read-only, no wallet).

- Brand: Orange `#FF5C34`, Cassis `#351E28`, white; Sora headlines, Funnel Sans body.
- `assets/stellar-sdk.min.js` is `@stellar/stellar-sdk` 16.4.1 (Apache-2.0, see `assets/stellar-sdk.LICENSE`), self-hosted so the page has no build step.
- `?address=G...` in the URL checks that address on load.

Preview locally:

```bash
cd site && python3 -m http.server 8765
# open http://127.0.0.1:8765
```

Hosting: not chosen yet. Any static host works (GitHub Pages, Vercel, Netlify, Cloudflare Pages).

## Hosting

GitHub Pages publishes this folder through `.github/workflows/pages.yml`
every time something in `site/` changes on `main`. The page lives at
https://ektamd02.github.io/Ruko/ once the repo is public. Until then the
workflow skips itself.

All links in the page are relative, so it works under the `/Ruko/` path.
