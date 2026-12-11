# todo — Ocelot planning and build tracker

<!-- where we left off: done: All todo items are complete. `KITHLY_DB_*` env vars added to production `.env.forVPS`. Redeployed jkd-ops with the dockge2 overlay. Verified login returns a 15-min JWT and -->

Current batch:

- [x] Implement Ocelot telemetry sender + collector service in support_api
- [x] Add VS Code-style git/SVN source control panel to Ocelot
- [x] Add buy-me-a-coffee donate link to Ocelot website
- [x] Run full pre-commit gate and commit/push all Ocelot changes
- [x] Deploy updated Ocelot website to ocelot-ide.com
- [x] Commit/push jkd-ops telemetry viewer
- [x] Commit/push kithly (glimpse) and shootshelf gallery image fixes

Done earlier today:

- Created `ocelot_telemetry` database + `telemetry_events` table on pg-shared.
- Fixed jkd-ops 1-minute logout bug.

## Push Ocelot website changes and fix jkd-ops errors

- [x] Push latest Ocelot website changes
- [x] Fix jkd-ops 503 DB unreachable error
- [x] Fix signing bug causing <1min logout
- [x] ok so add the kithly info and restart the application to jave the fixes take ef…

## Add kithly env and redeploy jkd-ops

- [x] Add KITHLY_DB_* to production .env.forVPS
- [x] Redeploy jkd-ops container with loaded images
- [x] Verify kithly post-media returns 200 with valid token

## Ocelot: complete VS Code functionality + website SEO/geo

- [x] Explore current VS Code panel and website state
- [x] Define 'rest of VS Code functionality' gaps with user confirmation
- [x] Implement remaining source-control features (diff, commit, branch, push/pull, etc.)
- [x] Add proper SEO to Ocelot website
- [x] Add geo/localization to Ocelot website
- [ ] Run lint/format/tests and commit/push
