# Disk space on the build Mac (2026-12-16)

**Task** (Robin, 2026-12-16): the 460 GB Mac kept running out of disk (free
space swung between 13 and 50 GB within a day; queued builds stopped below
15 GB). Free what is safe now and find a setup that holds.

## Measuring

`du` counts APFS clones and hardlinks once per path, so it overstates many
folders (the Omarchy VM: 37 GB by `du`, 10 GB real; the Sokki test-app data
folders: ~5 GB each by `du`, 0.01–0.8 GB real, because their models are
clones of the installed app's). Real bytes per file come from
`getattrlist(ATTR_CMNEXT_PRIVATESIZE)`, the bytes no other file shares;
summed per folder this matched what deleting actually freed.

## What refills the disk (real bytes, 16.12.)

| Source | Size | Note |
|---|---|---|
| Shared build folder `~/.cache/sokki-target` | 0 → 15 GB in 1 h | evening build bursts; emptied above 20 GB only when no job holds it |
| Worktree `src-tauri/target` with unmerged commits | 2–10 GB each | reclaim kept them however long idle, so it logged "reclaimed 0 MB" almost every run |
| `hm-publish` release build | ~10 GB per release | finish-release.sh now deletes it (16.12.) |
| sccache | 8 GB (cap was 15) | |
| Swap | 22.5 GB | 24 days uptime, a VM holding 20 GB of RAM |
| uv cache, Docker build cache | 8.4 + 4.9 GB per week | |

## What changed (Robin's OK, 16.12.)

- `build-slot` starts `sokki-reclaim-targets` below **60 GB** free (was 40).
- `sokki-reclaim-targets`: a worktree with commits beyond `meetings` loses
  its build output once nothing in it changed for **24 h** (source and
  commits stay). Dry run on 16.12.: one 36 h idle worktree qualified.
- sccache cap **8 GB** (was 15).
- The cleanup job runs **daily** (04:30, was Sundays), and a watcher runs
  it at once below 30 GB free.

Result: 13 GB free at 21:33, 73 GB at 22:30 (of that ~40 GB from personal
files and test data Robin chose to delete).
