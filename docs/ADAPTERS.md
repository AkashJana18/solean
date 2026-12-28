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
- Snapshot every account in the request's account list that exists after the
  step. Omit an account with zero lamports, because Agave purges it at the
  transaction boundary. Do not add accounts that were not in the request.
- A step can list the same account more than once. Every mention carries the same
  flags. Pass all of them to the VM in order, as one shared account rather than
  separate copies. A backend that cannot do this must exit non-zero.
- Apply the step's `clock_slot`, when present, to the VM's Clock sysvar before
  execution. Leaving the clock at its default is a backend difference, not a
  program difference.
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

The working implementation is
[`adapters/qedsvm-adapter/src/main.rs`](../adapters/qedsvm-adapter/src/main.rs).
It is the reference for a new adapter. The flow is:

1. Parse the request and check `schema_version`.
2. Register every non-builtin program with its ELF bytes.
3. Seed every declared account into a mutable account map.
4. For each step, build the instruction and pass the step's accounts to the VM.
5. Replace the account map entries from the VM's resulting accounts.
6. Snapshot every request account that exists, sorted by pubkey. Omit a
   zero-lamport account: the baseline treats it as closed.
7. Serialize one step observation per request step.

The qedsvm adapter also has a `build.rs` that calls `qedsvm-buildscript` to emit
the Lean link arguments. Cargo does not propagate link arguments from a
dependency, so a downstream binary must emit them itself. If you wrap a VM with a
similar native runtime, check whether it needs the same treatment.

The harness only depends on the JSON shape, not on the adapter's language or
dependencies.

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
- [ ] Every request account that exists appears in every snapshot. An account
      with zero lamports is closed and omitted.
- [ ] Custom error codes are preserved exactly.
- [ ] Logs are the VM's logs, not a summary.
- [ ] Compute units are reported in the VM's accounting units.
- [ ] The adapter records its own version in stderr or a side report.
- [ ] A test case exists that exercises success and failure.
