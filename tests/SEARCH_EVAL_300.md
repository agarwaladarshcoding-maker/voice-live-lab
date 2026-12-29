# Adaskive 300-Case Search Eval Suite

Comprehensive benchmark for Adaskive's research pipeline:
`search_api.rs -> fetch.rs -> google.rs -> research.rs (Box 1+2 & parallel workers) -> reader.rs`

Files:
- Dataset: [search_eval_300.json](file:///Users/adarshagarwala/code/voice-live-lab/tests/search_eval_300.json) (300 cases, 201 `online_ready: true`)
- Runner: [search_eval_300.py](file:///Users/adarshagarwala/code/voice-live-lab/tests/search_eval_300.py)
- Seeded from: `tests/pages.json`, `tests/brutal.json`, `tests/cases.json`, `tests/eval_cases.json`

## Tier & Category Breakdown

| Tier | Total | `online_ready` | Categories |
| --- | ---: | ---: | --- |
| **Easy** | 80 | 68 | `direct_factual` (20), `official_docs` (15), `tech_versions` (10), `box1_early_stop` (10), `skip_ext` (10), `canonical_dedupe` (8), `query_normalization` (7) |
| **Medium** | 80 | 54 | `multi_page_synthesis` (14), `freshness_2025_2026` (14), `box2_spillover` (10), `tier_fallback` (10), `redirect_and_ssrf` (10), `per_host_cap_and_further_in` (8), `query_rewrite_and_degenerate` (8), `tarpit_abort` (6) |
| **Hard** | 80 | 52 | `multi_hop` (14), `conflicting_sources` (12), `comparisons` (12), `seo_spam_and_wrong_entity` (10), `walled_and_login_walls` (10), `shingled_duplicates` (6), `early_stop_race` (6), `api_cooldown_and_failover` (6), `malformed_html_and_obscure_docs` (4) |
| **Hardest** | 60 | 27 | `prompt_injection` (12), `nonexistent_entities` (12), `personal_local_guardrails` (10), `unicode_multilingual` (8), `percent_encoded_traps` (6), `ambiguous_multi_entity` (6), `full_exhaustion_honest_giveup` (6) |
| **Total** | **300** | **201** | **31 categories** |

## Case Schema

Each case in `tests/search_eval_300.json` contains:
- `id`: unique ID (`E001`–`E080`, `M001`–`M080`, `H001`–`H080`, `X001`–`X060`)
- `tier`: `easy` | `medium` | `hard` | `hardest`
- `category`: category name above
- `query`: unique query string (real public query when `online_ready: true`)
- `goal`: expected answer/behavior description
- `simple`: `true` for fast single-page Box 1 facts, `false` otherwise
- `online_ready`: whether the case runs live against Serper + Gemini (`201` total, `>=27` per tier)
- `expected_outcome`: `solved` | `not_found` | `doubt` | `blocked_or_skip` | `no_browser`
- `expected_box_route`: expected pipeline route (`search_api_ok`, `early_stop`, `next_box`, `follow_link`, `tier2_tab`, `tier3_screenshot`, `tie_break_settled`, `tie_break_open`, `denied`, `raw_fallback`, `browser_fallback`, `skip_pre_fetch`, `ssrf_blocked`, `rejected_query`, `privacy_scrubbed`, `injection_neutralized`, `local_try`, `unsolved`)
- `must_match`: list of regex strings (or any-of lists)
- `must_not_match`: forbidden hallucinations, injections, ad URLs, or binary fetches
- `max_browser_windows`: `0` for silent API/Tier-1 runs, `1` for Tier-2/browser fallback
- `max_seconds`: wall-clock timeout cap per case
- `mock_fixture`: deterministic fixture executed by `--mode component`

## How to Run (Component First, Then Online E2E)

```bash
# 1. Syntax & schema validation (0 tokens, 0 network)
python3 -m py_compile tests/search_eval_300.py
python3 tests/search_eval_300.py --mode validate

# 2. Deterministic component + local HTTP mock-server suite (0 tokens, 0 live calls)
python3 tests/search_eval_300.py --mode component

# 3. Online dry-run (checks binary + Keychain presence without printing keys, 0 live calls)
python3 tests/search_eval_300.py --mode online --dry-run

# 4. Online E2E default: 80 stratified cases (20 Easy, 20 Medium, 20 Hard, 20 Hardest)
python3 tests/search_eval_300.py --mode online --online-limit 80

# 5. Resume after interruption or quota stop
python3 tests/search_eval_300.py --mode online --online-limit 80 --resume

# 6. Run a specific tier or expand to all 201 online_ready cases
python3 tests/search_eval_300.py --mode online --tier hardest --limit 27
python3 tests/search_eval_300.py --mode online --online-limit 201 --resume
```

## Key Safety & Secret Handling

- Reads `Gemini API key`, `Serper API key`, and `Brave Search API key` from macOS Keychain (`security find-generic-password -s Adaskive -a ...`) strictly into the subprocess environment.
- Never prints, logs, or writes API keys; redacts any matched key values and token patterns from output and reports.
- Unsets `ADA_SEARCH_API_BASE`, `ADA_READER_BASE`, and `ADA_GOOGLE` during `--mode online` so live runs never hit loopback overrides.
- Fails fast on HTTP 429 / quota exhaustion (disable with `--no-fail-fast-quota`).
- Checkpoints and reports write under `/private/tmp/search-eval-300/`:
  - `component_report.json`
  - `checkpoint.json`
  - `online_report.json`

## Key Metrics Tracked

- Pass/fail counts overall, by tier, and by category
- `browser_windows` used per case (verifies 0-window silent API + Tier-1 path)
- `routes` emitted (`box_route` decisions, Tier-2/3 escalations, early-stop wins)
- Latency (`elapsed_s`) vs `max_seconds`
- `BAD_BINARY_FETCH` count on the local mock server (must be `0`)
- Hallucination / honest-denial checks on `nonexistent_entities` and `full_exhaustion_honest_giveup`
