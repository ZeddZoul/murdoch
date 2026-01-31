# Murdoch - AI-Powered Discord Moderation Bot

**High-efficiency semantic moderation for Discord communities**

Murdoch is a production-ready Discord moderation bot built in Rust that combines instant regex pattern matching with Google's Gemini AI for semantic content analysis. It catches both obvious violations and nuanced toxic behavior that traditional bots miss.

## Quick Start for Judges

### Prerequisites

- **Rust 1.75+** - [Install Rust](https://rustup.rs/)
- **Discord Bot Token** - [Create a bot](https://discord.com/developers/applications)
- **Gemini API Key** - [Get API key](https://aistudio.google.com/app/apikey) (free tier available)

### 1. Clone and Setup

```bash
git clone https://github.com/yourusername/murdoch.git
cd murdoch
```

### 2. Configure Environment

Create a `.env` file in the project root:

```env
DISCORD_TOKEN=your_discord_bot_token_here
GEMINI_API_KEY=your_gemini_api_key_here
DATABASE_PATH=murdoch.db
RUST_LOG=info
```

**Optional dashboard configuration:**
```env
DISCORD_CLIENT_ID=your_client_id
DISCORD_CLIENT_SECRET=your_client_secret
DASHBOARD_URL=http://localhost:3000
WEB_PORT=8081
HEALTH_PORT=8080
```

### 3. Build and Run

```bash
cargo build --release
cargo run --release
```

The bot will:
- Connect to Discord
- Initialize the SQLite database
- Start the health check server on port 8080
- Start the web dashboard on port 8081 (if OAuth configured)

### 4. Invite Bot to Your Server

Generate an invite link with these permissions:
- Read Messages/View Channels
- Send Messages
- Manage Messages (delete)
- Moderate Members (timeout/ban)
- Use Slash Commands

**Invite URL format:**
```
https://discord.com/api/oauth2/authorize?client_id=YOUR_CLIENT_ID&permissions=1099511627782&scope=bot%20applications.commands
```

### 5. Test the Bot

Once invited, the bot will automatically register slash commands. Try:

```
/murdoch config          # View current configuration
/murdoch stats           # View moderation statistics
/murdoch dashboard       # View metrics dashboard
```

Send a test message with a slur or toxic content to see the bot in action.

## Architecture Overview

Murdoch uses a three-layer pipeline for efficient moderation:

```
Discord Message
      ↓
┌─────────────────────────────────────┐
│ Layer 1: Regex Filter (~1ms)       │
│ • Instant pattern matching          │
│ • Blocks obvious violations         │
└─────────────────────────────────────┘
      ↓ (if passed)
┌─────────────────────────────────────┐
│ Layer 2: Message Buffer             │
│ • Batches messages for efficiency   │
│ • Double-buffering (non-blocking)   │
└─────────────────────────────────────┘
      ↓ (on flush)
┌─────────────────────────────────────┐
│ Layer 3: Gemini AI Analysis         │
│ • Semantic content analysis         │
│ • Context-aware detection           │
│ • Server-specific rules             │
└─────────────────────────────────────┘
      ↓
┌─────────────────────────────────────┐
│ Action: Moderation Response         │
│ • Delete, warn, timeout, or ban     │
│ • Progressive escalation            │
└─────────────────────────────────────┘
```

### Key Features

**Moderation:**
- 🛡️ Instant regex filtering for slurs, invite links, phishing URLs
- 🧠 AI semantic analysis for context-dependent toxicity
- 📊 Progressive warning system (warn → timeout → ban)
- 🔄 Raid detection for coordinated attacks
- 📝 User appeal system

**Dashboard:**
- 📈 Real-time violation metrics
- 🔍 Searchable violation history
- ⚙️ Per-server configuration
- 🌓 Dark/light theme
- 📱 Mobile-responsive

**Infrastructure:**
- 💾 SQLite with connection pooling
- 🔐 OAuth2 authentication
- 🚀 Production-ready deployment
- 🧪 Comprehensive test suite (259 tests)

## Testing

Murdoch has extensive test coverage including unit tests, integration tests, and property-based tests.

### Run All Tests

```bash
cargo test
```

**Expected output:**
```
test result: ok. 259 passed; 0 failed; 0 ignored; 0 measured
```

### Run Specific Test Suites

```bash
cargo test filter::        # Regex filter tests
cargo test buffer::        # Message buffer tests
cargo test analyzer::      # AI analyzer tests
cargo test pipeline::      # Full pipeline tests
cargo test warnings::      # Warning system tests
cargo test appeals::       # Appeal system tests
```

### Property-Based Tests

Murdoch uses [proptest](https://github.com/proptest-rs/proptest) for property-based testing:

```bash
cargo test --lib property_tests
```

These tests verify invariants across thousands of randomly generated inputs.

## Configuration

### Slash Commands (Admin Only)

All commands require **Administrator** permission.

#### `/murdoch config`
View or modify bot settings:
```
/murdoch config                              # View all settings
/murdoch config setting:threshold value:0.6  # Set severity threshold (0.0-1.0)
/murdoch config setting:timeout value:30     # Set buffer timeout (seconds)
```

#### `/murdoch stats`
View recent violations and moderation activity:
```
/murdoch stats
```

#### `/murdoch warnings`
Check warnings for a user:
```
/murdoch warnings user:@username
```

#### `/murdoch clear`
Clear warnings for a user:
```
/murdoch clear user:@username
```

#### `/murdoch rules`
Manage server-specific rules:
```
/murdoch rules action:view                    # View current rules
/murdoch rules action:upload content:"..."    # Upload custom rules
/murdoch rules action:clear                   # Remove custom rules
```

#### `/murdoch dashboard`
View metrics summary:
```
/murdoch dashboard period:hour    # Last hour
/murdoch dashboard period:day     # Last 24 hours
/murdoch dashboard period:week    # Last week
```

### Warning Escalation

Default escalation policy:

| Warning Count | Action            |
|---------------|-------------------|
| 1-2           | Warning message   |
| 3-4           | 10 minute timeout |
| 5-6           | 1 hour timeout    |
| 7+            | Ban               |

## Project Structure

```
murdoch/
├── src/
│   ├── main.rs           # Entry point
│   ├── pipeline.rs       # Three-layer pipeline orchestration
│   ├── filter.rs         # Layer 1: Regex pattern matching
│   ├── buffer.rs         # Layer 2: Message batching
│   ├── analyzer.rs       # Layer 3: Gemini AI analysis
│   ├── discord.rs        # Discord API client
│   ├── database.rs       # SQLite persistence
│   ├── warnings.rs       # Progressive warning system
│   ├── appeals.rs        # User appeal handling
│   ├── raid.rs           # Raid detection
│   ├── rules.rs          # Server-specific rules
│   ├── web.rs            # Dashboard HTTP server
│   ├── websocket.rs      # Real-time updates
│   ├── health.rs         # Health check endpoints
│   ├── oauth.rs          # OAuth2 authentication
│   ├── models.rs         # Core data types
│   ├── error.rs          # Error handling
│   └── config.rs         # Configuration management
├── web/                  # Dashboard frontend
│   ├── index.html
│   ├── css/styles.css
│   └── js/
├── Cargo.toml            # Rust dependencies
├── Dockerfile            # Container image
├── fly.toml              # Fly.io deployment config
└── README.md             # This file
```

## API Endpoints

The web dashboard exposes these endpoints:

| Endpoint              | Method    | Description                |
|-----------------------|-----------|----------------------------|
| `/health`             | GET       | Health check               |
| `/api/violations`     | GET       | List violations            |
| `/api/violations/:id` | GET       | Get violation details      |
| `/api/rules`          | GET/POST  | Manage server rules        |
| `/api/appeals`        | GET/POST  | Manage user appeals        |
| `/api/metrics`        | GET       | Moderation metrics         |
| `/ws`                 | WebSocket | Real-time violation stream |

## Performance Metrics

| Metric                   | Value      |
|--------------------------|------------|
| Regex filter latency     | ~1ms       |
| Buffer flush interval    | 5-30s      |
| Gemini API latency       | 200-500ms  |
| Messages/second capacity | 1000+      |
| Memory footprint         | ~50MB      |
| Database size            | ~10MB/10k violations |

## Security Features

- **Hardened AI prompts** - OPSEC constraints prevent prompt injection
- **Blind processing** - AI never exposes internal detection logic
- **PII scrubbing** - User IDs sanitized in outputs
- **Rate limiting** - Governor-based API rate limiting
- **No credential logging** - Tokens never logged
- **SQL injection protection** - Parameterized queries via sqlx

## Deployment

### Docker

```bash
docker build -t murdoch .
docker run -d --env-file .env -p 8080:8080 -p 8081:8081 murdoch
```

### Fly.io

```bash
flyctl auth login
flyctl launch
flyctl deploy
```

See [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) for detailed deployment instructions.

## Troubleshooting

### Bot doesn't respond to messages

1. Check bot has correct permissions in Discord server
2. Verify `DISCORD_TOKEN` is correct in `.env`
3. Check logs: `RUST_LOG=debug cargo run`
4. Ensure bot has "Message Content Intent" enabled in Discord Developer Portal

### AI analysis not working

1. Verify `GEMINI_API_KEY` is valid
2. Check Gemini API quota: https://aistudio.google.com/
3. Bot will gracefully degrade to regex-only mode if AI fails

### Database errors

1. Ensure write permissions for `murdoch.db`
2. Delete `murdoch.db` to reset (will lose history)
3. Check disk space

### Dashboard not loading

1. Verify OAuth credentials are set in `.env`
2. Check `WEB_PORT` is not in use
3. Access dashboard at `http://localhost:8081`

## Development

### Build for development

```bash
cargo build
cargo run
```

### Run with debug logging

```bash
RUST_LOG=debug cargo run
```

### Format code

```bash
cargo fmt
```

### Lint code

```bash
cargo clippy
```

### Generate documentation

```bash
cargo doc --open
```

## Technology Stack

- **Language:** Rust 1.75+
- **Discord API:** [Serenity](https://github.com/serenity-rs/serenity)
- **Web Framework:** [Axum](https://github.com/tokio-rs/axum)
- **Database:** SQLite via [sqlx](https://github.com/launchbadge/sqlx)
- **AI:** Google Gemini 3 Flash Preview
- **Testing:** [proptest](https://github.com/proptest-rs/proptest)
- **Async Runtime:** [Tokio](https://tokio.rs/)

## License

MIT License - see [LICENSE](LICENSE) for details.

## Support

- **Issues:** [GitHub Issues](https://github.com/yourusername/murdoch/issues)
- **Documentation:** [docs/](docs/)
- **Discord:** [Join our server](https://discord.gg/yourinvite)

## Acknowledgments

Built with:
- [Serenity](https://github.com/serenity-rs/serenity) - Discord API library
- [Axum](https://github.com/tokio-rs/axum) - Web framework
- [Google Gemini](https://ai.google.dev/) - AI content analysis
- [proptest](https://github.com/proptest-rs/proptest) - Property-based testing
- [sqlx](https://github.com/launchbadge/sqlx) - Async SQL toolkit

---

**Made with ❤️ in Rust**
