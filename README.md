# J-PlatPat CLI - AI-ready

An AI-ready fetch tool for J-PlatPat (Japan Patent Office), designed for both humans and AI agents. It fetches structured patent data including title, abstract, filing date, applicants, inventors, IPC classifications, claims, and description from Japanese patents.

## Features

- **Fetch patent details** by patent number (e.g., "7000001", "2024-123456").
- **Formatted JSON output** including `description_paragraphs` and `claims`.
- **Headless mode** by default; use `--head` to show the browser.
- **Model Context Protocol (MCP)** support to integrate with AI agents.
- **Robust formatting**: Uses structured JSON for easy machine consumption.

## Installation

### Easy Install (Recommended)

**Linux & macOS:**
```bash
curl -fsSL https://raw.githubusercontent.com/sonesuke/jplatpat-cli/main/install.sh | bash
```
> Note: On Linux, this installs to `~/.local/bin` without requiring `sudo`. Make sure `~/.local/bin` is in your `PATH`.

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/sonesuke/jplatpat-cli/main/install.ps1 | iex
```

### From Source (Cargo)
If you have Rust installed, you can build from source:
```bash
cargo install --path .
```

## Model Context Protocol (MCP)

`jplatpat-cli` supports the [Model Context Protocol](https://modelcontextprotocol.io/), allowing AI agents (like Claude Desktop) to fetch patents directly from J-PlatPat.

### Available Tools

| Tool Name | Description | Parameters |
|---|---|---|
| `fetch_patent` | Fetch details (metadata, description, claims) of a specific patent. | `patent_id` (required, e.g., "7000001", "2024-123456") |
| `execute_cypher` | Execute a Cypher query on a loaded patent dataset. | `dataset` (required), `query` (required) |

### Usage
To start the MCP server over `stdio`:
```bash
jplatpat-cli mcp
```

### Configuration for Claude Desktop

Add this to your `claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "jplatpat-cli": {
      "command": "/path/to/jplatpat-cli",
      "args": ["mcp"]
    }
  }
}
```

## CLI Usage

### CLI Commands

| Command | Description | Example |
|---|---|---|
| `fetch` | Fetch a single patent's metadata and data. | `jplatpat-cli fetch 7000001` |
| `config` | Manage configuration settings. | `jplatpat-cli config --set-browser "/path/to/chrome"` |
| `mcp` | Start the MCP server over stdio. | `jplatpat-cli mcp` |

### Fetch patent details

Fetch a single patent's metadata, description, and claims.
```bash
jplatpat-cli fetch 7000001
```

### Fetch by publication number

```bash
jplatpat-cli fetch 2024-123456
```

### Show the browser window

Useful for debugging.
```bash
jplatpat-cli fetch 7000001 --head
```

### Verbose output

```bash
jplatpat-cli fetch 7000001 --verbose
```

## Configuration

This tool relies on a compatible Chrome/Chromium installation for scraping.

### Manage Configuration

```bash
# Show current configuration and config file path
jplatpat-cli config

# Set custom browser path
jplatpat-cli config --set-browser "/path/to/chrome"
```

### Configuration File

The configuration file is located at:
- **Linux/macOS**: `~/.config/jplatpat-cli/config.toml`
- **Windows**: `%APPDATA%\jplatpat-cli\config.toml`

```toml
browser_path = "/usr/bin/google-chrome"

chrome_args = [
    "--no-sandbox",
    "--disable-setuid-sandbox"
]
```

### Docker/DevContainer Environment

```toml
chrome_args = [
    "--no-sandbox",
    "--disable-setuid-sandbox",
    "--disable-gpu"
]
```

Alternatively, set the `CI=true` environment variable to automatically add these flags.

## License

MIT
