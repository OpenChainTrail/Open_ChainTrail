# Most wanted: the unnamed wallets a name would help most

<!-- Written by `cargo run --release -p ct-verify --example most_wanted -- --write` (ADR-0106); do not edit. What is known of an address goes in crates/ct-verify/examples/most_wanted/notes.toml. -->

Services that ChainTrail's own test traces end at, or come from when traced backward, and that no built-in label names. The first of each list is where one name helps most. A place here says only that nobody is named: not who holds the address, and nothing bad about it. Know one of them? [Suggest a name](LABEL_CORRECTIONS.md#suggesting-a-name), with proof the project can check.

Read from 261 public payments kept in this repository for tests, never from a user's trace. 115 more are left aside to measure naming on (`named_ends`), and 14 could not be replayed with today's labels.

## Bitcoin (52)

The first 25 are shown; 38 more addresses with fewer than 100 transactions are left off, since a name would serve them once.

| # | Address | Traces | Share of the money | Movements | Payments to it seen | Known |
|---:|---|---:|---:|---:|---:|---|
| 1 | `1Y2sKhUZvsP2EANpKra3FaFZufHq5VEwT` | 1 | 99% | 68,030 | 2 |  |
| 2 | `1KSuWHN6Hc36tJmYtk4RyAbkKDtNjACRX9` | 1 | 99% | 62,569 | 2 | one lookup site says Cryptopia without a source: a lead to confirm |
| 3 | `19mJhZAZsRCC6abZXRrz8jQixTqEWfrXUM` | 1 | 99% | 24,887 | 2 |  |
| 4 | `19FAWb2DEuH6tvFs9esKberJzYz7ghY58n` | 1 | 99% | 9,431 | 2 | WalletExplorer groups it with 9.2 million addresses: that group says nothing |
| 5 | `115C3r4VtEHHmpB8ybX2p8wXiFJdvErf74` | 1 | 91% | 1,432 | 1 | a payment traced backward came from it |
| 6 | `1FaMdUvwXQiLJ7CQpw3ZrL7bkVgZuQmzNg` | 1 | 83% | 7,181 | 1 |  |
| 7 | `3LbNVJhA1DF5JrGw1QVu2oRAAvZxyv9d7T` | 1 | 62% | 397 | 13 |  |
| 8 | `32xa6raK7CtUb8fPbFHux9vQKZ7DqNLYb3` | 1 | 51% | 56,884 | 4 |  |
| 9 | `bc1qqklgjygam28aa3sptq9sgnjy9j42f9fllvj02e` | 1 | 52% | 13,707 | 1 | a payment traced backward came from it |
| 10 | `1Po88ALhB8aDvvLM7n1QqZt2J48t2BbMKT` | 1 | 49% | 30,081 | 6 |  |
| 11 | `bc1qsm5a57t55ll0wnwhw0fej82e2emapl46pqc6x7` | 1 | 47% | 29,613 | 1 | a payment traced backward came from it |
| 12 | `1CeqdwGuLtFhRPJSJAxTML21pMZpT7kLU7` | 1 | 42% | 8,107 | 1 |  |
| 13 | `17Facz3wsHhwKNBYT3DCJDGcNf4rdhrPgk` | 1 | 39% | 34,400 | 4 |  |
| 14 | `1HpQJikpAKFinDG6y4yNWfTjo1FP43HmwG` | 1 | 20% | 11,571 | 15 |  |
| 15 | `3N4MLouzSwVkdayNf5UXPQG3tJZDaFHWEf` | 1 | 23% | 158 | 13 |  |
| 16 | `1Btc2UrZTqcbjLrr8trx66K9TozQmKeDGN` | 1 | 10% | 167,824 | 2 | a payment traced backward came from it |
| 17 | `bc1qyemk24czaa6a2nr89nrz775ewvptxg7yfe750u` | 1 | 14% | 142,747 | 2 |  |
| 18 | `1PdBiUNQahmKi3qsfPFoUzPNFBCsxSo4em` | 1 | 18% | 17,870 | 11 |  |
| 19 | `1Jp3YswRCQKhtxH9EoYustkioSXgHh1AYr` | 1 | 13% | 7,889 | 8 |  |
| 20 | `3GmBeHvCSF2kaabLNjYXr5eaxidw2Euq8g` | 1 | 10% | 304 | 16 |  |
| 21 | `198N378grF2bE7CLhfe1ZvQRBP5XXy9gxc` | 1 | 15% | 292 | 13 |  |
| 22 | `1L3moKent5TmMkNf8XYTgJcX1fjmbDF4go` | 1 | 14% | 238 | 12 |  |
| 23 | `144j8zKBXLA3yz3w7j4XBJ2cwkAQczW38k` | 1 | 11% | 123 | 13 |  |
| 24 | `bc1q7cyrfmck2ffu2ud3rn5l5a8yv6f0chkp0zpemf` | 1 | 4% | 3,160,175 | 1 | a payment traced backward came from it |
| 25 | `bc1q7dmjqztn342e7qyl4tlfyqc8mju8ny7me8vm4n` | 1 | 6% | 411,762 | 0 | a payment traced backward came from it |

## Ethereum (16)

| # | Address | Traces | Share of the money | Movements | Payments to it seen | Known |
|---:|---|---:|---:|---:|---:|---|
| 1 | `0x0eb157bca8d0278f19c59b14459d81eecf2992b2` | 1 | 100% | not counted | 21 | a payment traced backward came from it |
| 2 | `0x140d85a20bea3fb7b4eba9ae4e0e1fe8583f2411` | 1 | 100% | not counted | 20 | a payment traced backward came from it |
| 3 | `0x2c04eee230849966dbd18058423aa8fd92412451` | 1 | 100% | not counted | 1 | a payment traced backward came from it |
| 4 | `0x2d5b2d1308567d2ee52d0ed87295ab4b163410e2` | 1 | 100% | not counted | 6 | a payment traced backward came from it |
| 5 | `0x78a087fcf440315b843632cfd6fde6e5adccc2c2` | 1 | 100% | not counted | 5 | a payment traced backward came from it |
| 6 | `0xe0d2b1b20dde48eba67b7ae5481ca329d1a80933` | 1 | 100% | not counted | 8 | a payment traced backward came from it |
| 7 | `0xf011ae7df968f628f1497f29765e0c469957b5ec` | 1 | 91% | 1,911 | 1 |  |
| 8 | `0xc4f9ee31626c8dee0ec02744732051e8b416e63e` | 1 | 98% | not counted | 15 | a contract |
| 9 | `0x01facd1477e6df9e27fe9f0a459aaa0769c9af82` | 1 | 99% | not counted | 5 |  |
| 10 | `0x93d8edbc42e547c571ce5af95f70c291d706925c` | 1 | 99% | not counted | 1 | a contract |
| 11 | `0xb35dff36ff3d686a63353fa01327f3ff4874cf21` | 1 | 99% | not counted | 1 | a contract |
| 12 | `0x7175d1fa4461676ab8831483770ff84483f26501` | 1 | 99% | not counted | 1 | a contract |
| 13 | `0xc137c3135eb8e94aa303d52c607296ba470e1a57` | 1 | 99% | not counted | 1 |  |
| 14 | `0x253553366da8546fc250f225fe3d25d0c782303b` | 1 | 2% | 10,724 | 2 | a contract |
| 15 | `0x029b12327a9b5b1964d3da841a376c9934d5bbf4` | 1 | 4% | 1,762 | 361 |  |
| 16 | `0x7ba146ff574035b437d2cdf7cb79ac7a5db756e1` | 1 | 9% | not counted | 21 |  |

## Tron (14)

| # | Address | Traces | Share of the money | Movements | Payments to it seen | Known |
|---:|---|---:|---:|---:|---:|---|
| 1 | `THHkzube6aEmXkphU6Dsei4gXdRbv98jKz` | 1 | 100% | not counted | 38 | a payment traced backward came from it |
| 2 | `TKpww1BGBM7Kxda3ELCWWRVgMwcvx8e8t5` | 1 | 100% | not counted | 3 | a payment traced backward came from it |
| 3 | `TLAfSJWjj6pLoeWwziJ3kWNne6MymCfUie` | 1 | 100% | not counted | 26 | a payment traced backward came from it |
| 4 | `TLwCveYwnW9GdC159GzNprTNvTW6QiY54k` | 1 | 100% | not counted | 28 |  |
| 5 | `TM2BVm496J5FysTBnhdszTKPjBZ4daU29q` | 1 | 100% | not counted | 13 | a payment traced backward came from it |
| 6 | `TNcdGXoeineToTJhjXryCwp3xnr2dbsU75` | 1 | 100% | not counted | 9 | a payment traced backward came from it |
| 7 | `TQSNa2LvmubHpnAcrn5hzuwF28LeDNfUDx` | 1 | 100% | not counted | 41 |  |
| 8 | `TWSzJdEBaYuJH9CNa1gKDzCLTHspCZwXoG` | 1 | 100% | not counted | 1 | a payment traced backward came from it |
| 9 | `TW3WXRdrzU61oVdu8uQyxzGVfYefGqkCmt` | 1 | 99% | not counted | 28 |  |
| 10 | `TGtVmCrawZpiBPhFtTZhtwLGC24XyVuhZU` | 1 | 59% | not counted | 22 |  |
| 11 | `TNF5wyWSmmAo4GxMd2NXZBtSHw47D2JnU4` | 1 | 45% | not counted | 23 | a payment traced backward came from it |
| 12 | `TF4ghcKakQWeHd3CCkY4WpvREE1PAiNzcK` | 1 | 11% | 2,725 | 0 | a payment traced backward came from it |
| 13 | `TR59yF3ZCUStcD1Z9dt6mvnS4sXSuB2D2S` | 1 | 11% | 2,236 | 2 | a payment traced backward came from it |
| 14 | `THxFTRJsz65XzsPa8yqyuVqquF63f6ybjD` | 1 | 3% | 3,997 | 0 | a payment traced backward came from it |

## OP Mainnet (2)

| # | Address | Traces | Share of the money | Movements | Payments to it seen | Known |
|---:|---|---:|---:|---:|---:|---|
| 1 | `0x5800249621da520adfdca16da20d8a5fc0f814d8` | 1 | 66% | 10,034 | 2 | a contract |
| 2 | `0x2297aebd383787a160dd0d9f71508148769342e3` | 1 | 5% | 10,331 | 1 | a contract |

## Base (1)

| # | Address | Traces | Share of the money | Movements | Payments to it seen | Known |
|---:|---|---:|---:|---:|---:|---|
| 1 | `0xa383a72e000c056cceaa9305b7b5d2d90887fbfd` | 1 | 54% | 10,332 | 0 | a payment traced backward came from it |

**Traces**: test traces with at least 1% of their money there; the cases of one court filing count as one. **Share of the money**: its average share of those traces' money. **Movements**: what the data source counted at the address when the trace was recorded; some sources stop counting early, and most test traces do not ask. **Payments to it seen**: transactions in the recordings that pay it, a place to start grouping from.
