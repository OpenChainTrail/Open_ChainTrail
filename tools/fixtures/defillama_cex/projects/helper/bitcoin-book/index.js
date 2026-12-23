const imports = [
  ["bitmex", "./bitmex.js"],
  ["kucoin", "./kucoin.js"],
  ["okex", "./okex.js"],
  ["chakra", "./chakra.js"],
  ["bitkub", "./bitkub-cex.js"],
];
const { sumTokensExport } = require("../sumTokens.js");
const fetchers = require("./fetchers.js");

const p2pb2b = ["bc1qsllhrk7w4e4kprc5qhqtqg9p6e83ektc2d7qma"];

const ssiProtocol = ["1BH4rZH7ptWyjim6fLJDp9t8Jp2DgXiBDM"];

const bitomato = ["bc1qgmtx3caf8rlxmzw703ga2sljv3rkkj39e4ysk9"];

const lbank = ["1MZwhQkkt9wy8Mwm4rx5W3AYiDCJLasffn"];

// Derived from the signer set's current aggregate key on Stacks, because the reserve
// address rotates whenever that key does. See ./sbtc.js.
const { stacksSBTC } = require("./sbtc.js");

const magpie = [
  "1FoGLbVfpN6e35J45vXSwqsTSajcSxXcYF",
  "bc1ppgxcpqq7vm5ckl3unryndeqheut8lanjtpng9jwxjdv6m53w9wuqx4fqy8",
];

function getBTCExport(key, opts = {}) {
  if (!module.exports[key]) throw new Error(`No export found for ${key}`);
  const value = module.exports[key];

  if (Array.isArray(value)) return sumTokensExport({ ...opts, owners: value });

  if (typeof value === "function")
    return async (api) => {
      let owners = await value(api);
      return sumTokensExport({ ...opts, owners })(api);
    };

  throw new Error(`Unsupported BTC export type for ${key}`);
}

module.exports = {
  probit: [
    "19EgVpboqNjortWyhJSDAGRvHDtduqiSfr",
    "19AtrEvJv7UY75tvWkXMxLUAYibxpZhFfN",
    "17PpCEuQUT7xxP1ocfhvFdwQyrB5dG1dQP",
    "bc1qauuwm79lmmhyddqe0j5y3dd3t65k50ge003ssw",
  ],
  hashkey: [
    "bc1qyvppkaa74d9jvtz664a6uxmj09hf0eyg3uhx4h",
    "1DywJMqHHMWuP7xyfkRqJZCEe7GdEKFRcp",
  ],
  hashkeyExchange: [
    "bc1qqe394jlqq86muq23d4vrnhzzvcv8jnepgt8lx7",
    "bc1qvf35autwy0knhh3sj7suupmw3w94r4r9c2ry5z", // 2025-03-07
    "1NfJSiqBw4fb74KgVQrPsk5W5aqitAD1Xv",
    //    "bc1qlrawqecuwgpzzwh04pkhtfsqsk33kald22ds3c", // bosera funds https://www.bosera.com/english/index.html
    "18oxobhCNKnHjb7nEFDmPdXbCZthFWezrm",
    "bc1q9d5lq9psmkx9rtgewjgez7csg45faak2cccew8", // 2025-05-26
  ],
  okcoin: [
    // we only added wallets with more than 0.1 BTC
    "bc1q2s3rjwvam9dt2ftt4sqxqjf3twav0gdx0k0q2etxflx38c3x8tnssdmnjq",
  ],
  coinex: [
    /* all empty addresses
    '189myj1KAbiCWfqWhT6Td4noANKBuag3QN',
    '1C2Pxf3ghtKyM4mKC3xSLKrN33YcKnKF2a',
    '1JZw5HYSoAEfvGGVQ4U2JihZaQkjcXrr2i',
    '16M3n9p6CLATDnpsJNTjCn22AaxzErxg5V',
    '15cYMF4jcRwpcbjENMdMizCzAmd7Pc51So',
    '18JQXgQ4GjZAuYCy1fNAFGHVEAWUui2q9h',
    '1LGbUy11yMaNC9s73q7vEad8JTZyczCima',
    '1DGXwH2gzBYM6UrVE57DaaQ3hJJm3s32YK',
    '152GodsXfK5kYMdH4spzYD3Ttm1u2oNipN',
    '18oxoXCq5mah3GjLjGCS3BRTQxxN7738rL',
    '1H21g458T25SnAzvFDJiBrcyhfwHiCH5YF',
    '14BhR6aE8Fkt2c8E1m2ydx76fBz5kpt62K',
    '1Ef59jZsv87uAcwBZdDhNxiSbCceQ6bFTA',
    '14ukjw4r3UFC5A8yvG7yt2GdvLUHEWtskS',
    '141TDnaiLEW1vE5xd42Dw8HEhDCA2qrZTr',
    '1Ew9SPwBHY8GjHd3uBxhtGcvVmyBN7PHcw',
    '1LYrQCjUf54vf9G4qwFpJQ9RCyL2DprPqQ',
    */
    "bc1qqz623jyqdsh2w5y5kdmzk2ws6mzr2mt2etv5gx",
    "31nXEifPqiUL3hqfTP5epd93s3ShNLnWL4",
  ],
  twentyOneCo: [
    "1HTGi4tfXSEtcXD4pk6S3vBs3s64hWY1pW",
    "12WZhMFFLHQ4rCMSkeBfbJXRk7aGWyBh1M",
  ],
};
