# Stellar Horizon Ledger-Gap Alerts

`StellarStreamService` tracks the last-seen ledger (`stream.lastLedger`) per account stream and emits a structured operator warning whenever the ledger gap between consecutive events exceeds the configured threshold.

## Configuration

| Environment Variable | Default | Description |
| :--- | :--- | :--- |
| `STELLAR_LEDGER_GAP_ALERT_THRESHOLD` | `100` | Maximum allowed ledger gap before logging `Stellar ledger gap exceeded threshold`. |

## Operator Response

When `Stellar ledger gap exceeded threshold` appears in logs:
1. Check Horizon connectivity and stream reconnect logs (`Stellar payment stream connected`).
2. Verify that Redis cursor keys (`stellar:stream:cursor:<address>`) are intact and advancing.
3. Replay missed transactions if a gap occurred during a Redis flush or manual cursor reset.
