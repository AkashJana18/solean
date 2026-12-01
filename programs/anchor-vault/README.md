# Anchor vault fixture

A small Anchor token vault used by the build-diff suite. It is a real Anchor
program with:

- a PDA state account;
- an associated token account created for the vault;
- an SPL Token deposit signed by the owner;
- an SPL Token withdraw signed by the vault PDA;
- Anchor account constraints and an emitted event.

Source: `MidTermDev/lean-Solana-client`, `tests/programs/anchor-vault`, MIT
licensed. The program is unchanged. See
https://github.com/MidTermDev/lean-Solana-client/tree/main/tests/programs/anchor-vault.

| File | Target | SHA-256 |
| --- | --- | --- |
| `anchor_vault-v0.so` | sBPF v0 | `d160ceb2ddb305c2e342a7f8b8cee98af898087e36cf51982eb1968f09776154` |
| `anchor_vault-v3.so` | sBPF v3 | `8ee6a9e32fc2332db3e32d2b32ae0b91d93cb9b87567f40cf3c10fec4d76c879` |

Build both targets with:

```bash
./build.sh
```

The build uses Anchor 0.32.1 and the installed Solana platform tools. The case at
`build-diff/anchor-vault-v0-v3.toml` covers initialize, deposit, and withdraw.
