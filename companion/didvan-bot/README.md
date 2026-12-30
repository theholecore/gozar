# Didvan Companion Telegram Bot (`didvan-bot`)

Standalone Telegram management bot for the Didvan Control Plane. Runs outside `didvan-server` as an optional companion process and communicates solely over Didvan's REST API via `didvan-sdk`.

## Environment Variables

- `TELEGRAM_BOT_TOKEN`: Bot token from `@BotFather`
- `DIDVAN_URL`: Panel base URL (default `http://127.0.0.1:8443`)
- `DIDVAN_API_KEY`: Scoped `dv_live_*` API key from Didvan
- `DIDVAN_BOT_ADMIN_IDS`: Comma-separated Telegram numeric user IDs allowed to run admin commands
- `DIDVAN_MINIAPP_URL`: Optional HTTPS panel URL shown as a Telegram Mini App button in `/start`

## Commands

- `/start`: Shows help and Mini App launcher button for authorized admins
- `/stats`: Fleet user counts and total traffic summary
- `/users`: Lists active users and quota usage
- `/user <username>`: Displays subscription link and status for a user
- `/purge_expired`: Deletes expired users via `DELETE /api/v1/users/expired`
