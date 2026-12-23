const { cexExports } = require('../projects/helper/cex')

const configs = {
  '21-co': {
    bitcoin: "twentyOneCo",
    solana: {
      owners: [
        "FvLsZiM3g2ZnehkK42c4EoLASBdchKnqzxyAEmGhViZq"
      ]
    },
    ripple: {
      owners: [
        "rHTG5htCXSNtcXDhFkaSsvB1s1ah6WYrFW"
      ]
    },
    litecoin: {
      owners: [
        "LbgDyHCVc6UwsKuDzt5jKwFdG5TLsN5tbf"
      ]
    },
    polkadot: {
      owners: [
        "161fEUkrGhhAog8QG1ik3sfch9UzPdvAJtUwRH6WZnsgqkuw"
      ]
    },
    cardano: {
      owners: [
        "addr1q976xcl3r2vt6he4q3rq6lyq8832v5mgpdds0e84z7vn0hma5d3lzx5ch40n2pzxp47gqw0z5efksz6mqlj029uexl0snqdsul"
      ]
    },
    doge: {
      owners: [
        "DMbNFKqJpr9B9XPfZL5zbgMTvzpN7h7sfz"
      ]
    },
    bep2: {}
  },
  'probit': {
    ethereum: {
      owners: [
        "0x72e5263ff33d2494692d7f94a758aa9f82062f73",
        "0xaD285fDEDFC0D5f944A33e478356524293c7eC68",
        "0xf71afe21cd32959113fc47ae2ef886b43a9413d5"
      ]
    },
    bsc: {
      owners: [
        "0xd6a4452eebde830888cee4a395126831ab16250c",
        "0xf4be044ba7461d8444ed53f9ec7490781e08e3b7",
        "0x898fce2414a1347c0e12bde6b28b75843fd9bbad"
      ]
    },
    bitcoin: "probit",
    fantom: {
      owners: [
        "0xc78600a92caf0fcf6990e7ea7381bf4297054f86",
        "0x06ffd89a07b078d4a1a1d9947a28e95825f9c35c",
        "0x813e711993fc8ec29e9e45fb3a7e47f8c33ca64f"
      ]
    },
    polygon: {
      owners: [
        "0xfaef9cc9bf46c386c58a3e86ffffbf77969ca149",
        "0x29b6e9abf51fc7d4581f6cbd1a9d5392fa7fa78f",
        "0xdba24f19bce0f32ea4273faea7c01d7f9d4f91d6"
      ]
    },
    tron: {
      owners: [
        "TPkn5zpxXr8jaNqvgVoFanTsvXCbNXJ8GB",
        "TGEwJxVErWagXnriZATPMBFFbbeuad9m3h",
        "TYiFSQG4dfdWh8RWETsvJn4fvXdZ8bEL7t"
      ]
    },
    ripple: {
      owners: [
        "rwXEHNNuf3nctzXLtvL5JnQJGMyUZYGrVc",
        "rsA9ijHjo7hAkitc9GsXsiwXzqGs7eoeqr",
        "rEa9cAYavjfxvmdJExr1PMGxoPYzAUZXGb"
      ]
    },
    solana: {
      owners: [
        "BX145kKanqBmeud72ir44iMFVAfaak4y933rgbMc2H52",
        "FavWP1KXVVNZLTYjfSBWPanxbVeCW4A3pJ96hn2GRWGR"
      ]
    }
  },
  'hashkey': {
    ethereum: {
      owners: [
        "0x5569fd6991d1802dbee9bdd67e763fe7be67c7a9",
        "0xcBEA7739929cc6A2B4e46A1F6D26841D8d668b9E"
      ]
    },
    bitcoin: "hashkey",
    litecoin: {
      owners: [
        "ltc1qzjsgswkenmy9v6vm2jvkddeczwfuy9q7rshtxh",
        "LXeSRVh6WPan3u5AxEZkvvn1srKnN5BiAm"
      ]
    },
    optimism: {
      owners: [
        "0x5691a157ce38f1b362ab4a686ec7616fb04ba6f1",
        "0xC7556Bb9EB188888b1cce25c3587C36Be0809EC4"
      ]
    },
    arbitrum: {
      owners: [
        "0x03248f4759Ef5c4FdDd959aa07a5294e00B03e44",
        "0x25a58cee7928b3d6c1d392ebe1a97318aa5ff2f2"
      ]
    },
    avax: {
      owners: [
        "0x9bc72c8bb18d27bad9d0936be5d5e68fe2d37a29"
      ]
    },
    polygon: {
      owners: [
        "0xAa0400E5a90f697230638DbE76D9C49e4aC745B4"
      ]
    },
    tron: {
      owners: [
        "TYs8Aupg4iXDhifXm1kaCb1MfMcPjLn5RE",
        "TZBcnxpRJcYJkbVMCi6g69BZmTmNACQxpD"
      ]
    },
    bsc: {
      owners: [
        "0x8d13018cf3a136c4c6f6fad37ba880b4677a91d4",
        "0x6a276a58c5194ef196b58442f627dba070cb37bf"
      ]
    },
    solana: {
      owners: [
        "GDui3zpJC1xdnddCM2Vjp5Hnj97pQH1gDAHctyavx5iQ",
        "CrK188sdwoXzMCukUhwDdZmE3fEjsMfESwz8P8o5XbgT"
      ]
    },
    ton: {
      owners: [
        "UQBmo9W_9TZNlVzzH6f_L8CIC4N5GrYs3o8sjUsLXRzLHEU2",
        "UQDxsCGvjT-wPp-R-OePbXl4UwsVZs-02PItnmzaAuUxXAi2"
      ]
    },
    scroll: {
      owners: [
        "0x08c974911e29a7b23899139fb53fdb99aa6cab76",
        "0xdd261309c5b32c006f6ad9a0f16b872392479cdb"
      ]
    }
  },
  'hashkey-exchange': {
    avax: {
      owners: [
        "0xb016ebc8a1440aff7bf098b8f165af65eb898738",
        "0xa108b99c315c22673f7f5b5ca172a21628cf8334",
        "0xB7D06ea243337d98C93c11Fd114cDd50768F264e"
      ]
    },
    bitcoin: "hashkeyExchange",
    ethereum: {
      owners: [
        "0x7ffbafdc1e4f0a4b97130b075fb4a25f807a1807",
        "0xee1bf4d7c53af2beafc7dc1dcea222a8c6d87ad9",
        "0xffe15ff598e719d29dfe5e1d60be1a5521a779ae",
        "0x48ee4a557e291c2a48d227e8a8dbe2217a825682",
        "0x0100dc5672f702e705fc693218a3ad38fed6553d"
      ]
    },
    litecoin: {
      owners: [
        "ltc1qh6w8epz4ycm2smpmnhfauqach28qr4ge6jffyv",
        "LSNjwQ1RGR5rbVDzCwrWiMQF8rdqVRGcPu",
        "ltc1q4qexj7a62h9uxkk0wyt55s0v8qkrc2vqdsnv02"
      ]
    },
    polygon: {
      owners: [
        "0xecd094b51bafbd7bffdf1f4fef067c5d197a1b75",
        "0xee4f6df29617f00b12f85ee56c68962cbeac16aa"
      ]
    },
    doge: {
      owners: [
        "DEovrjDhPB36kwvbyNtiYVrbWv1ahR1jQv",
        "D5qVwCrcNwNFyt4Ju4ASVKxbiYHMnjcGyj",
        "DNq9QyJTg2DTqpBemA66qVtk3VRPR6QpvH"
      ]
    },
    solana: {
      owners: [
        "HwEiRVn4ryKsTq6jECQHepLtUv2GVBfdibC4JjTDj8Su",
        "C9nsmzfv4cjkDJ8CgxSdFZnnRR1MwTyuYr6ip4nL5q3u"
      ]
    },
    ton: {
      owners: [
        "UQDd4CJlAR48mUvAJpPagHqp3AaZOs8st6Vs3tpRLbFuURT4",
        "UQDFHcps8sIKIA8Uts9n33vUhxiTPQFdtPZsGgTUlsWNVFeL"
      ]
    },
    arbitrum: {
      owners: [
        "0xF04671a9Fd6470aA01C35f713C4ae75458920592"
      ]
    },
    optimism: {
      owners: [
        "0x1557601DBA8A9Bbe3a18471A6fdb0416E2db0Ea3"
      ]
    },
    polkadot: {
      owners: [
        "16ceMbQrLZgd9mTyxe72s5KZtUcFcLDx4Kr6diijxVU21RoA"
      ]
    },
    aptos: {
      owners: [
        "0x846763265925e39951ad4f795cae687f9f22466583332f7c9e3ab1943fdad8b8"
      ]
    },
    tron: {
      owners: [
        "TR9ahL7bk9jUKzgsEPdAhssYkKPW6T45N8",
        "TQV6pEPGuyVxjUF6AJRtTELuaXaa9qLnoy"
      ]
    }
  },
  'okcoin': {
    ethereum: {
      owners: [
        "0xd30b438df65f4f788563b2b3611bd6059bff4ad9",
        "0x4a8f1f5b2a3652131eac54a6f183a4a2cf44a9a6",
        "0x2ce910fbba65b454bbaf6a18c952a70f3bcd8299",
        "0xa28062bd708ce49e9311d6293def7df63f2b0816",
        "0x964b78ef2925f24c3a8d270c10522638dee5f17f",
        "0xd7efcbb86efdd9e8de014dafa5944aae36e817e4"
      ]
    },
    bitcoin: "okcoin",
    tron: {
      owners: [
        "TQ7wK19fhZZqLdj2Xcw2e6Ejs3cTZbfBbF"
      ]
    },
    avax: {
      owners: [
        "0x5793da1b0c41c7db8e3eb8dbcd18fdca94a58535"
      ]
    },
    polygon: {
      owners: [
        "0x0f51a310a4dd79d373eb8be1c0ddd54570235443"
      ]
    },
    okexchain: {
      owners: [
        "0x5b73841a54f6f2e8b179f1801f664f470d7f37ea"
      ]
    },
    methodology: "This wallets where collect from here https://www.okcoin.com/proof-of-reserves/download Audit ID 500509486 , 06/08/2023, 19:00:00. We are only tracking BTC wallets with more than 0.1 BTC. We are only tracking ETH wallets with more than 100$."
  },
}

const fileConfigs = [
  'gate-us',
]
// keys that are protocol metadata rather than chain configs
const META_KEYS = ['methodology', 'hallmarks', 'misrepresentedTokens', 'doublecounted']

for (const name of fileConfigs)
  configs[name] = require(`./${name}.js`)

const allProtocols = {}
for (const [name, rawConfig] of Object.entries(configs)) {
  const config = { ...rawConfig }
  const meta = {}
  for (const k of META_KEYS) {
    if (config[k] !== undefined) { meta[k] = config[k]; delete config[k] }
  }
  allProtocols[name] = Object.assign(cexExports(config), meta)
}

// expose the configs for the duplicate-owner checker
Object.defineProperty(allProtocols, '_rawConfigs', { value: configs, enumerable: false })
module.exports = allProtocols
