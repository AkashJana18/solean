# Adding a backend

`solean` compares normalized observations. It does not need to know how a VM
works. A new VM is either an in-process Rust backend or an out-of-process command
that speaks the batch protocol.

Prefer the command protocol. It keeps the VM's dependencies out of this crate and
makes the adapter easy to replace when the VM is pre-1.0.

A working qedsvm adapter is in `adapters/qedsvm-adapter`. Use it as the reference
implementation when writing another one.

## Protocol in one page

The harness starts the command once per case, writes one JSON request to stdin,
closes stdin, and reads one JSON response from stdout. Non-zero exit status is a
backend error, not a divergence. Stderr is included in the error message.

Request:

```json
{
  "schema_version": 1,
  "case_name": "counter/increment-and-return",
  "programs": [
    {
      "name": "counter",
      "id": "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz",
      "builtin": false,
      "path": "/abs/path/counter.so",
      "sha256": "f276f2d3..."
    }
  ],
  "accounts": [
    {
      "name": "counter",
      "pubkey": "11111111111111111111111111111111",
      "lamports": 1000000,
      "owner": "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz",
      "executable": false,
      "data": "hex:0000000000000000"
    }
  ],
  "payer": "11111111111111111111111111111111",
  "steps": [
    {
      "program_id": "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz",
      "accounts": [
        {"pubkey": "11111111111111111111111111111111", "is_signer": false, "is_writable": true}
      ],
      "data": "hex:01"
    }
  ]
}
```

Response:

```json
{
  "schema_version": 1,
  "steps": [
    {
      "outcome": {"kind": "success"},
      "logs": ["Program log: counter ok"],
      "compute_units": 210,
      "return_data": "hex:0100000000000000",
      "accounts": [
        {
          "pubkey": "11111111111111111111111111111111",
          "lamports": 1000000,
          "owner": "4D8KeegzuFvypMYfQjwbcParZgEzWtebV6BRon6hBdYz",
          "executable": false,
          "data": "hex:0100000000000000"
        }
      ]
    }
  ]
}
```

Rules:

- Return exactly one step observation per request step, in order.
- Snapshot every account in the request's account list after the step. Do not add
  accounts that were not in the request.
- Normalize errors into `custom`, `vm`, or `backend`. Do not put a backend
  diagnostic in `custom`.
- Compute units must be the VM's own accounting, not a wall-clock estimate.
- The response's `schema_version` must match the request.

## See the request

Before writing an adapter, print the exact request it will receive:

```bash
cargo run -- inspect --case cases/lean-counter.toml
```

The output includes the resolved program paths, account addresses, watch set,
and instruction data. It is the same JSON that `cmd:<path>` writes to stdin.

## Adapter shape

A qedsvm adapter is roughly:

```rust,ignore
use std::io::{self, Read, Write};
use qedsvm::SVM;

fn main() -> anyhow::Result<()> {
    let mut raw = String::new();
    io::stdin().read_to_string(&mut raw)?;
    let request: solean::backends::cmd::CmdRequest = serde_json::from_str(&raw)?;

    let mut svm = SVM::default();
    for program in &request.programs {
        if program.builtin {
            continue;
        }
        let path = program.path.as_ref().expect("non-builtin program path");
        svm.add_program(&program.id.parse()?, &std::fs::read(path)?);
    }
    for account in &request.accounts {
        svm.set_account(account.pubkey.parse()?, account.into());
    }

    let mut steps = Vec::new();
    for step in &request.steps {
        let result = svm.process_instruction(step.into())?;
        steps.push(result.into());
    }

    serde_json::to_writer(io::stdout(), &solean::backends::cmd::CmdResponse {
        schema_version: 1,
        steps,
    })?;
    Ok(())
}
```

The conversions in that sketch are yours to write. The harness only depends on
the JSON shape.

## Testing an adapter

Use the hidden mock to test the protocol wiring without a real VM:

```bash
cargo run -- run --case cases/system-transfer.toml \
  --baseline litesvm \
  --candidate cmd:target/debug/solean \
  --candidate-arg __mock-backend \
  --candidate-arg --mode \
  --candidate-arg lamports
```

Then run the real adapter and inspect the first divergence:

```bash
cargo run -- corpus \
  --dir cases \
  --baseline litesvm \
  --candidate cmd:./target/release/qedsvm-adapter
```

## Checklist

- [ ] The adapter exits non-zero on a programming error and zero on a valid run.
- [ ] The response has one step per request step.
- [ ] Every request account appears in every snapshot, including accounts with
      zero lamports and empty data.
- [ ] Custom error codes are preserved exactly.
- [ ] Logs are the VM's logs, not a summary.
- [ ] Compute units are reported in the VM's accounting units.
- [ ] The adapter records its own version in stderr or a side report.
- [ ] A test case exists that exercises success and failure.
