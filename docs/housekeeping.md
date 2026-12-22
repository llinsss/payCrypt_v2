# Housekeeping Service

`backend/services/HousekeepingService.js` runs periodic cleanup tasks to keep the
application's data store healthy. This document describes each cleanup task,
its schedule, and the failure behavior.

## Cleanup tasks and schedules

| Task | What it cleans up | Schedule |
| --- | --- | --- |
| `cleanupExpiredSessions` | Session records whose `expiresAt` is in the past | Every hour (`0 * * * *`) |
| `cleanupOldExports` | Export artifacts older than the retention window (default 7 days) | Daily at 02:00 (`0 2 * * *`) |
| `cleanupStaleLocks` | Distributed locks whose lease has expired | Every 15 minutes (`*/15 * * * *`) |

Schedules are registered with the worker scheduler in `backend/workers.js`, which
imports `HousekeepingService` and registers the housekeeping job on startup.

## Failure behavior

Each cleanup task is executed independently. If one task throws an error, the
error is logged and the remaining tasks still run in the same housekeeping
cycle. A failure in one task never prevents the others from completing.

## Monitoring

After each task completes, `HousekeepingService` logs the number of records
cleaned at `INFO` level, for example:

```
[Housekeeping] cleanupExpiredSessions cleaned 42 records
```

These log lines can be used to build dashboards and alerts for cleanup volume
and failures.

## Tests

Unit tests for each cleanup task, the failure-isolation behavior, and the
INFO-level record-count logging live alongside the service tests under
`backend/services/__tests__/HousekeepingService.test.js`.
