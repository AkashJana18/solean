# LeanClient adapter

`solean` can use LeanClient's `leansol run` as a third backend. LeanClient is MIT
licensed and runs on Linux x86-64.

The adapter reads the normal `solean` batch request, invokes `leansol run` once
per step, parses its text output, and writes the normal batch response.

## Setup

Download the release binary:

```bash
curl -L -o leansol-x86_64-linux \
  https://github.com/MidTermDev/lean-Solana-client/releases/download/v0.19.0/leansol-x86_64-linux
chmod +x leansol-x86_64-linux
```

## Run

```bash
LEANSOL_BIN=$PWD/leansol-x86_64-linux \
cargo run -- run \
  --case cases/qedsvm/lean-noop.toml \
  --baseline litesvm \
  --candidate cmd:python3 \
  --candidate-arg adapters/leanclient/solean_leansol.py
```

The first useful cases are `lean-noop`, `lean-vault`, and `lean-hashcheck`. They
do not depend on return data or owner changes, which `leansol run` does not
print.

## Test the adapter itself

```bash
python3 -m unittest adapters/leanclient/test_adapter.py -v
```

The test uses `fake_leansol.py`, so it runs on macOS and does not need LeanClient.

## Limits

- `leansol run` prints text, not JSON. The adapter parses the lines it prints.
- It does not print return data, owner changes, or executable changes. Cases
  must not depend on those.
- LeanClient's error formatter collapses some custom errors. Start with success
  and standard VM error cases.
- The binary is Linux x86-64 only. Use Linux, WSL, or a Linux container.
- The adapter keeps account state between steps and updates only the accounts
  `leansol` prints, which are the accounts passed to the instruction.
