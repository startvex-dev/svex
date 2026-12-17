# STARTVEX SVEX Mainnet presale

Source and dependency lockfile for the SVEX presale program deployed on Solana Mainnet.

| Field | Deployment |
|---|---|
| Program | `HYfg5mj6J3DuNH2rTfdRF7DAdVqeJtuUio5UkXApNMbk` |
| ProgramData | `EoJnqPxsio1dqUAjpyVavsHNPt7PsF9DBsxUMhdkYqWi` |
| Deployment slot | `476271109` |
| SVEX mint | `BN76vBHuchebLcN5Fa8oF4UfdvipeG49Z9EDhdBa2uSR` |
| SHA-256 | `b54a93e691f98504843ae4e4d80054338dcc5dc8d33aa45cca95d9b2b5fcf444` |

[Program on Solana Explorer](https://explorer.solana.com/address/HYfg5mj6J3DuNH2rTfdRF7DAdVqeJtuUio5UkXApNMbk)

## Reproduce the build

This snapshot was built with `solana-cargo-build-sbf 3.1.10`, Platform Tools
`v1.52`, and the bundled Rust compiler `1.89.0`. Use the locked dependencies
and enable the `mainnet` feature.

```sh
cargo build-sbf -- --locked --features mainnet
solana --url https://api.mainnet-beta.solana.com program dump \
  HYfg5mj6J3DuNH2rTfdRF7DAdVqeJtuUio5UkXApNMbk svex-mainnet.so
cmp target/deploy/svex_sale.so svex-mainnet.so
shasum -a 256 target/deploy/svex_sale.so svex-mainnet.so
```

On December 17, 2026, the two binaries matched byte for byte. The Explorer
badge requires a separate [Solana Verify submission](https://solana.com/developers/docs/programs/verified-builds).
