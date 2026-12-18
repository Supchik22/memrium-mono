//! Crypto: `crypto`, `crypto btc` or `crypto 0.5 eth` in the launcher shows prices from CoinGecko; picking a result
//! copies the number.

/// (what is typed, CoinGecko's id)
const COINS: &[(&str, &str)] = &[
    ("btc", "bitcoin"), ("eth", "ethereum"), ("usdt", "tether"), ("usdc", "usd-coin"), ("bnb", "binancecoin"),
    ("sol", "solana"), ("xrp", "ripple"), ("doge", "dogecoin"), ("ada", "cardano"), ("trx", "tron"),
    ("ton", "the-open-network"), ("dot", "polkadot"), ("ltc", "litecoin"), ("link", "chainlink"),
    ("avax", "avalanche-2"), ("xmr", "monero"), ("shib", "shiba-inu"), ("bch", "bitcoin-cash"),
];

/// Shown when no coin is named.
const USUAL: [&str; 3] = ["btc", "eth", "sol"];

/// The amount and the coins of `query`, as (symbol, id). A word that is no symbol is taken for CoinGecko's own id.
pub fn wanted(query: &str) -> (f64, Vec<(String, String)>) {
    let mut amount = 1.0;
    let mut coins = Vec::new();
    for word in query.split_whitespace() {
        let word = word.to_ascii_lowercase();
        if let Ok(n) = word.replace(',', ".").parse::<f64>() {
            if n.is_finite() && n > 0.0 {
                amount = n;
            }
        } else if word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && coins.len() < 6 {
            let known = COINS.iter().find(|c| c.0 == word || c.1 == word);
            coins.push(known.map_or((word.clone(), word.clone()), |c| (c.0.to_string(), c.1.to_string())));
        }
    }
    if coins.is_empty() {
        coins = COINS.iter().filter(|c| USUAL.contains(&c.0)).map(|c| (c.0.to_string(), c.1.to_string())).collect();
    }
    (amount, coins)
}

pub fn address(coins: &[(String, String)]) -> String {
    let ids: Vec<&str> = coins.iter().map(|c| c.1.as_str()).collect();
    format!("https://api.coingecko.com/api/v3/simple/price?ids={}&vs_currencies=usd,uah&include_24hr_change=true", ids.join(","))
}

/// Cents where they matter, digits after them for coins that cost less.
pub fn number(n: f64) -> String {
    let places = if n >= 1.0 { 2 } else if n >= 0.01 { 4 } else { 8 };
    let text = format!("{n:.places$}");
    let (whole, rest) = text.split_once('.').unwrap_or((&text, ""));
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(' ');
        }
        grouped.push(c);
    }
    format!("{grouped}.{rest}")
}

/// (what to copy, title, subtitle) for each coin of the answer.
pub fn lines(body: &[u8], amount: f64, coins: &[(String, String)]) -> Vec<(String, String, String)> {
    let Ok(answer) = serde_json::from_slice::<serde_json::Value>(body) else { return Vec::new() };
    coins
        .iter()
        .filter_map(|(symbol, id)| {
            let c = answer.get(id)?;
            let usd = c.get("usd")?.as_f64()? * amount;
            let mut under = Vec::new();
            if let Some(uah) = c.get("uah").and_then(|v| v.as_f64()) {
                under.push(format!("{} ₴", number(uah * amount)));
            }
            if let Some(change) = c.get("usd_24h_change").and_then(|v| v.as_f64()) {
                under.push(format!("{change:+.2}% / 24h"));
            }
            under.push("CoinGecko".into());
            let of = if amount == 1.0 { symbol.to_uppercase() } else { format!("{amount} {}", symbol.to_uppercase()) };
            Some((number(usd).replace(' ', ""), format!("{of} = ${}", number(usd)), under.join(" · ")))
        })
        .collect()
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "../wit", world: "launcher-extension" });

    use exports::memrium::plugin::launcher::{Guest, Hit, Outcome};
    use memrium::plugin::host;

    struct Crypto;

    /// A line that says why there are no prices; picking it does nothing.
    fn said(title: &str) -> Vec<Hit> {
        vec![Hit { id: String::new(), title: title.into(), subtitle: Some("CoinGecko".into()), icon: None }]
    }

    impl Guest for Crypto {
        fn search(query: String) -> Vec<Hit> {
            let (amount, coins) = crate::wanted(&query);
            let got = host::fetch(&host::Request { url: crate::address(&coins), post: None, content_type: None });
            let response = match got {
                Ok(r) => r,
                Err(e) => {
                    host::log(&format!("{e:?}"));
                    return said("No answer from the price service");
                }
            };
            if response.status == 429 {
                return said("Asked too often: try again in a minute");
            }
            let lines = crate::lines(&response.body, amount, &coins);
            if lines.is_empty() {
                return said("No such coin");
            }
            lines.into_iter().map(|(id, title, under)| Hit { id, title, subtitle: Some(under), icon: None }).collect()
        }

        fn activate(id: String) -> Outcome {
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit() || b == b'.') { Outcome::Copy(id) } else { Outcome::Nothing }
        }
    }

    export!(Crypto);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_names_coins_and_an_amount() {
        let (amount, coins) = wanted("0,5 ETH");
        assert_eq!((amount, coins[0].1.as_str()), (0.5, "ethereum"));
        assert_eq!(wanted("").1.len(), 3);
        assert!(address(&wanted("btc a&b=1").1).contains("ids=bitcoin&vs"));
    }

    #[test]
    fn an_answer_becomes_lines() {
        let body = br#"{"bitcoin":{"usd":100000,"uah":4200000,"usd_24h_change":-1.234}}"#;
        let got = lines(body, 2.0, &wanted("btc").1);
        assert_eq!(got[0].0, "200000.00");
        assert_eq!(got[0].1, "2 BTC = $200 000.00");
        assert_eq!(got[0].2, "8 400 000.00 ₴ · -1.23% / 24h · CoinGecko");
        assert!(lines(b"{}", 1.0, &wanted("btc").1).is_empty());
    }
}
